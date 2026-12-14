"""CPU checks of the exact baked brush stream read by the renderer (no adapter)."""
import struct, unittest
from pathlib import Path
BASE=Path(__file__).resolve().parents[1]/'src'/'fx'
MARK=struct.Struct('<hhhhBBB')
def brushes(blob,frame):
    start,end=struct.unpack_from('<II',blob,4*frame)
    return list(MARK.iter_unpack(blob[start:end]))
class DragonArtTests(unittest.TestCase):
    def test_keys_align_with_recorded_combat_release_and_pulse_window(self):
        import json
        trace=BASE.parents[2]/'sim'/'tests'/'move-vectors.jsonl'
        with trace.open(encoding='utf8') as source: rows=[json.loads(line) for line in source]
        for name,key,sound in [('cinder','sp.yosai.0','fireball'),('ink','super.yosai','dragonBreath')]:
            move=next(r for r in rows if r['id']=='mv.'+key)
            calls=[r for r in rows if r['id']=='exec.'+key and r['t']=='call']
            frames=[r for r in rows if r['id'].startswith('exec.'+key+'.f') and r['t']=='frame']
            first=next(r['f'] for r in frames if r['act'])
            self.assertEqual(first,move['startup']+1)
            self.assertEqual([r['f'] for r in calls if r['name']=='sfx' and r['args'][0]==sound],[first])
            pulses=[r['f'] for r in calls if r['name']=='breath']
            self.assertEqual(pulses,[f for f in range(first,first+move['active']) if f%3==0])
            blob=(BASE/f'dragon_{name}.bin').read_bytes()
            self.assertEqual(struct.unpack_from('<I',blob)[0]//4-1,move['total'])
            self.assertTrue(all(brushes(blob,f) for f in pulses))
    def test_fight_clock_art(self):
        for name,s,a,r in [('cinder',12,30,20),('ink',20,50,26)]:
            with self.subTest(name=name):
                file=BASE/f'dragon_{name}.bin'
                self.assertTrue(file.is_file(),f'missing authored {name} effect')
                blob=file.read_bytes(); rows=[brushes(blob,i) for i in range(s+a+r)]
                self.assertEqual(struct.unpack_from('<I',blob,4*len(rows))[0],len(blob))
                self.assertEqual(rows[-1],[]); self.assertTrue(all(rows[:-2]))
                extent=lambda row:max(max(x0,x1) for x0,y0,x1,y1,*_ in row)/4096
                self.assertLess(extent(rows[s]),0.28); self.assertGreater(extent(rows[s+1]),0.94)
                for i,row in enumerate(rows):
                    self.assertLessEqual(len(row),180)
                    for x,y,u,v,w,c,alpha in row:
                        self.assertTrue(-1200<=min(x,u)<=max(x,u)<=4400,(name,i,x,u))
                        self.assertTrue(max(abs(y),abs(v))<=3200,(name,i,y,v))
                        self.assertNotEqual((x,y),(u,v)); self.assertTrue(0<w<100 and 0<c+1<=8 and 0<alpha<=235)
                self.assertEqual(len({tuple(row) for row in rows[s+1:s+a+1]}),a)
                self.assertLess(sum(m[-1] for m in rows[-3]),sum(m[-1] for m in rows[s+a])*.13)
if __name__=='__main__': unittest.main()
