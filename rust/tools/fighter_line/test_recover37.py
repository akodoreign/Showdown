"""Offline: no Comfy calls, no production writes. Run with py -3.11 -B."""
import contextlib
import io
import json
from pathlib import Path

import unittest
import tempfile
from concurrent.futures import ThreadPoolExecutor
from unittest.mock import patch
from uuid import uuid4
from PIL import Image, ImageDraw
import recover37 as r
from line import Line
from test_bake_worker import glb

SCRIPT = Path(__file__).with_name('recover37.py')


SCRATCH = Path.home()/'AppData/Local/hermes/cache/scratch'


def fixture(root,f):
    """Build a real Line board and tiny synthetic inputs, independent of Production."""
    d=root/f/'v001'; d.mkdir(parents=True)
    art=root/(f+'-reference.png'); bust=root/'busts'/f/'neutral.png'; bust.parent.mkdir(parents=True)
    img=Image.new('RGB',r.ref.SIZE,(150,151,154)); dr=ImageDraw.Draw(img)
    dr.rectangle((365,78,468,108),fill=(192,133,100)); dr.rectangle((240,220,590,1060),fill=(38,49,92))
    img.save(d/'guide.png'); img.resize((32,32)).save(art); img.resize((16,16)).save(bust)
    guide=r.sha(d/'guide.png'); (d/'guide.sha').write_text(guide)
    spec=dict(fighter=f,item=1,reference=str(art),bust=str(bust),art_sha256=r.sha(art),bust_sha256=r.sha(bust),version=1,seed=123)
    line=Line(root); line.seed([spec]); stage=r.stage_for(f)
    with line.db() as c:
        row=r.row_for(c,f); j=dict(spec,id=row['id']); c.execute('UPDATE jobs SET status=?,note=? WHERE id=?',('hold',stage+': fixture',row['id']))
    def save(n,x): (d/n).write_text(json.dumps(x))
    def history(rec,success):
        pid=rec['prompt_id']; ev='execution_success' if success else 'execution_interrupted'
        return dict(prompt=[0,pid,rec['graph']],status=dict(completed=success,status_str='success' if success else 'error',messages=[[ev,dict(prompt_id=pid)]]),outputs={'8':{'images':[]}} if success else {})
    save('job.json',j); simple={k:j[k] for k in ('fighter','item','version','seed')}
    pid=str(uuid4()) if stage=='shape' else r.ORIGINAL[f]
    ref=dict(prompt_id=pid,graph=r.recipe(j,'reference',pid,guide),identity=dict(simple,guide_sha256=guide,art_sha256=j['art_sha256'],bust_sha256=j['bust_sha256']))
    if stage=='shape':
        (d/'reference.png').write_bytes((d/'guide.png').read_bytes()); ref['output_sha256']=guide
        save('source.json',dict(path=str(d/'reference.png'),sha256=guide)); save('mask.json',dict(accepted=True))
        plate=Image.new('RGBA',(32,32)); ImageDraw.Draw(plate).rectangle((4,3,27,28),fill='blue'); plate.save(d/'plate.png'); ph=r.sha(d/'plate.png'); (d/'plate.sha').write_text(ph)
        sid=r.ORIGINAL[f]; shape=dict(graph=r.recipe(j,stage,sid,ph),identity=dict(stage=stage,job=simple,plate_sha256=ph),prompt_id=sid,guard_tripped=True)
        save('shape-receipt.json',shape); save('shape-history.json',history(shape,False)); save('shape-graph.json',shape['graph']); save('reference-history.json',history(ref,True))
    elif f!='katsuo': ref['interrupted']=True; save('reference-history.json',history(ref,False))
    save('reference-receipt.json',ref); return d


class StableWindow(unittest.TestCase):
    def test_wait_for_full_stable_window(self):
        import recover37 as rec
        from unittest.mock import Mock
        base=13*rec.GIB
        with patch.object(rec,'fresh',side_effect=[base,base-4096,base,base+4096]):
            self.assertEqual(rec.stable_samples(Mock(),None,None,None),[base-4096,base,base+4096])
    def test_persistent_decline_stops(self):
        import recover37 as rec
        from unittest.mock import Mock
        with patch.object(rec,'fresh',side_effect=[13*rec.GIB-i for i in range(30)]):
            with self.assertRaisesRegex(ValueError,'declining'): rec.stable_samples(Mock(),None,None,None)

class Lease(unittest.TestCase):
    def test_busy_then_resume(self):
        import recover37 as rec
        with tempfile.TemporaryDirectory() as tmp, patch.object(rec.ref,'LOCK',Path(tmp)/'heavy.lock'):
            lock=rec.ref.LOCK
            lock.write_text(json.dumps({'job':'katsuo'}))
            def queue(action,tag,*args):
                self.assertEqual((action,tag),('acquire','gendo'))
                self.assertEqual(rec.load(lock)['job'],'katsuo')
                self.assertGreater(int(args[-1]),0)
                lock.write_text(json.dumps({'job':tag}))
            op=rec.Live()
            with patch.object(op,'heavyq',side_effect=queue) as q:
                op.acquire('gendo')
                op.acquire('gendo')
                q.assert_called_once()

class DryRun(unittest.TestCase):
    def test_first_cli_is_offline_and_classifies_the_eight_originals(self):
        self.assertTrue(SCRIPT.exists(), 'missing offline recovery CLI')
        with tempfile.TemporaryDirectory(dir=SCRATCH) as tmp:
            root=Path(tmp)
            for f in r.ORIGINAL: fixture(root,f)
            before={p:r.sha(p) for p in root.rglob('*') if p.is_file()}; output=io.StringIO()
            with patch.object(r,'ROOT',root),patch('socket.socket',side_effect=AssertionError('network in dry run')),contextlib.redirect_stdout(output): r.main([])
            self.assertEqual(before,{p:r.sha(p) for p in root.rglob('*') if p.is_file()}); rows=json.loads(output.getvalue())
        self.assertEqual({r['fighter'] for r in rows}, set('gendo shizue haruki mitsue tamotsu sayo sachiko katsuo'.split()))
        for row in rows:
            self.assertEqual(row['action'], 'reconcile-same-id' if row['fighter'] == 'katsuo' else 'terminal-guard; needs live gates', row)


class Fixture(unittest.TestCase):
    fighter='gendo'

    def setUp(self):
        temp=tempfile.TemporaryDirectory(dir=SCRATCH); self.addCleanup(temp.cleanup)
        self.root=Path(temp.name); self.f=self.fighter
        self.d=fixture(self.root,self.f)
        sock=patch('socket.socket',side_effect=AssertionError('network in offline recovery test')); sock.start(); self.addCleanup(sock.stop)


class Intent(Fixture):
    def test_only_one_committed_dispatch_permit_even_across_racing_connections(self):
        self.assertTrue(hasattr(r,'reserve'), 'missing durable stage reservation')
        a=r.reserve(self.root,self.f)
        def compete(_): return r.claim_intent(self.root,a)
        with ThreadPoolExecutor(2) as ex: results=list(ex.map(compete,range(2)))
        self.assertEqual(sum(x is not None for x in results),1)
        saved=r.audit(self.root,self.f)
        self.assertEqual(saved['action'],'reconcile-only')
        self.assertEqual(saved['prompt_id'], next(x['prompt_id'] for x in results if x))
        self.assertIsNone(r.claim_intent(self.root,r.reserve(self.root,self.f)))

    def test_changed_plate_rejected_before_claim(self):
        original=r.load(self.d/'shape-receipt.json')
        (self.d/'plate.png').write_bytes(b'wrong'); (self.d/'plate.sha').write_text(r.sha(self.d/'plate.png'))
        with self.assertRaisesRegex(ValueError,'mismatch'): r.audit(self.root,self.f)
        self.assertEqual(original,r.load(self.d/'shape-receipt.json'))
        self.assertFalse((self.d/'recover37').exists())


class Fake:
    """Only the transport, heavy lease, resource samples and clock are fake."""
    def __init__(self,d):
        self.d=d; self.t=0; self.held=None; self.sent=[]; self.history={}; self.q={8188:[],8189:[]}; self.free=13*r.GIB; self.lost=False
        self.input={}; self.floor_samples=[]; self.blob=glb()
        for name in ('shape','reference'):
            rp=d/(name+'-receipt.json'); hp=d/(name+'-history.json')
            if rp.exists():
                rec=r.load(rp); pid=rec['prompt_id']; node='2' if name=='reference' else '1'
                self.input[rec['graph'][node]['inputs']['image']]=(d/('guide.png' if name=='reference' else 'plate.png')).read_bytes()
                if hp.exists(): self.history[pid]=r.load(hp)
    def acquire(self,tag): self.held=tag
    def check(self,tag): r.need(self.held==tag,'lost lease')
    def release(self,tag): self.check(tag); self.held=None
    def clock(self): return self.t
    def sleep(self,n): self.t+=n
    def ram(self): return self.free
    def resources(self,d): return 40*r.GIB,False
    def queues(self): return self.q
    def hist(self,port,pid): return self.history.get(pid)
    def upload(self,port,name,raw): self.input[name]=raw
    def verify_input(self,port,name,raw): r.need(self.input[name]==raw,'remote input changed')
    def no_partial(self,*args): pass
    def submit(self,port,rec):
        self.sent.append(rec['prompt_id']); self.success(rec)
        if self.lost: raise TimeoutError('lost response')
    def success(self,rec):
        graph=rec['graph']; pid=rec['prompt_id']; record={'type':'temp','filename':'preview.png','subfolder':''}
        if '20' in graph:
            prefix=graph['20']['inputs']['filename_prefix']; sub,name=prefix.rsplit('/',1)
            outs={'20':{'files':[dict(type='output',filename=name+'_00001_.glb',subfolder=sub)]}}
        else: outs={'8':{'images':[record]}}
        self.history[pid]=dict(prompt=[0,pid,graph],outputs=outs,status=dict(status_str='success',completed=True,messages=[['execution_success',{'prompt_id':pid}]]))
    def view(self,port,record): return self.blob if port==8189 else (self.d/'guide.png').read_bytes()


class Shape(Fixture):
    def test_second_guard_trip_returns_hold_not_another_attempt(self):
        op=Fake(self.d)
        def pressure(port,rec):
            op.sent.append(rec['prompt_id']); op.free=3*r.GIB; op.q[port]=[('running',rec['prompt_id'],rec['graph'])]
        def cancelled(port,kind,pid):
            graph=op.q[port][0][2]; op.q[port]=[]
            op.history[pid]=dict(prompt=[0,pid,graph],outputs={},status=dict(status_str='error',completed=False,messages=[['execution_interrupted',{'prompt_id':pid}]]))
        with patch.object(op,'submit',side_effect=pressure),patch.object(op,'cancel',create=True,side_effect=cancelled):
            result=r.apply(self.root,self.f,op,timeout=10)
        self.assertEqual(result['action'],'hold'); self.assertIsNone(op.held)
        with self.assertRaises(ValueError): r.apply(self.root,self.f,op)
        self.assertEqual(len(op.sent),1)

    def test_lost_reply_advances_verified_shape_once_preserving_evidence(self):
        self.assertTrue(hasattr(r,'apply'),'missing apply state machine')
        op=Fake(self.d); op.lost=True; old=(self.d/'shape-receipt.json').read_bytes()
        result=r.apply(self.root,self.f,op,timeout=5)
        self.assertEqual(result['action'],'paint'); self.assertEqual(len(op.sent),1)
        self.assertIsNone(op.held); self.assertEqual((self.d/'shape.glb').read_bytes(),glb())
        self.assertIn(old,[p.read_bytes() for p in (self.d/'recover37').rglob('shape-receipt.json')]); self.assertEqual(r.load(self.d/'shape-receipt.json')['prompt_id'],op.sent[0])
        with self.assertRaises(ValueError): r.apply(self.root,self.f,op)
        self.assertEqual(len(op.sent),1)

    def test_crash_at_dispatch_and_unknown_uuid_never_repost_or_unlock(self):
        op=Fake(self.d)
        with patch.object(op,'submit',side_effect=KeyboardInterrupt), self.assertRaises(KeyboardInterrupt): r.apply(self.root,self.f,op,timeout=2)
        self.assertIsNotNone(op.held); pid=r.audit(self.root,self.f)['prompt_id']
        result=r.apply(self.root,self.f,op,timeout=2)
        self.assertEqual(result['action'],'operator-reconciliation'); self.assertEqual(result['prompt_id'],pid)
        self.assertEqual(op.sent,[]); self.assertIsNotNone(op.held)

    def test_changed_remote_predecessor_input_rejects_successor(self):
        op=Fake(self.d); rec=r.load(self.d/'shape-receipt.json'); op.input[r.input_name(rec,8189)]=b'changed remote plate'
        with self.assertRaisesRegex(ValueError,'remote input'): r.apply(self.root,self.f,op,timeout=2)
        self.assertFalse(op.sent)

    def test_torn_promotion_restarts_without_replacing_prior_or_reposting(self):
        op=Fake(self.d); real=r.bake._atomic
        def fail_receipt(path,data):
            if path==self.d/'shape-receipt.json': raise OSError('power loss')
            return real(path,data)
        with patch.object(r.bake,'_atomic',side_effect=fail_receipt), self.assertRaisesRegex(OSError,'power loss'): r.apply(self.root,self.f,op,timeout=2)
        self.assertTrue((self.d/'shape.glb').is_file()); self.assertEqual(r.apply(self.root,self.f,op)['action'],'paint')
        self.assertEqual(len(op.sent),1)

    def test_low_ram_cannot_consume_successor(self):
        op=Fake(self.d); op.free=11*r.GIB
        with self.assertRaises(ValueError): r.apply(self.root,self.f,op,timeout=2)
        self.assertFalse(op.sent); self.assertIsNone(op.held); self.assertIsNone(r.state(self.root,r.reserve(self.root,self.f))['intent'])


class Timeout(Fixture):
    fighter='katsuo'
    def test_foreign_work_on_other_port_prevents_interrupt(self):
        op=Fake(self.d); rec=r.load(self.d/'reference-receipt.json'); op.free=7*r.GIB
        op.q={8188:[('running',rec['prompt_id'],rec['graph'])],8189:[('pending',str(uuid4()),{})]}
        with patch.object(op,'cancel',create=True,side_effect=AssertionError('foreign queue')):
            result=r.apply(self.root,self.f,op,timeout=3)
        self.assertEqual(result['action'],'operator-reconciliation'); self.assertIsNotNone(op.held); self.assertFalse(op.sent)

    def test_history_read_timeout_does_not_starve_owned_guard_cancellation(self):
        op=Fake(self.d); rec=r.load(self.d/'reference-receipt.json'); pid=rec['prompt_id']; calls=[]
        op.free=8*r.GIB; op.q[8188]=[('running',pid,rec['graph'])]
        with patch.object(op,'hist',side_effect=TimeoutError), patch.object(op,'cancel',create=True,side_effect=lambda *args:calls.append(args)):
            result=r.apply(self.root,self.f,op,timeout=3)
        self.assertEqual(result['action'],'operator-reconciliation'); self.assertEqual(calls,[(8188,'running',pid)])
        self.assertIsNotNone(op.held)

    def test_low_ram_after_completed_timeout_defers_collection_not_terminal_failure(self):
        op=Fake(self.d); rec=r.load(self.d/'reference-receipt.json'); op.success(rec); op.free=7*r.GIB
        with self.assertRaisesRegex(ValueError,'defer'): r.apply(self.root,self.f,op,timeout=5)
        op.free=13*r.GIB
        self.assertEqual(r.apply(self.root,self.f,op,timeout=5)['action'],'matte'); self.assertEqual(op.sent,[])

    def test_collect_original_timeout_to_matte_with_no_post(self):
        op=Fake(self.d); op.success(r.load(self.d/'reference-receipt.json'))
        result=r.apply(self.root,self.f,op,timeout=5)
        self.assertEqual(result['action'],'matte'); self.assertEqual(op.sent,[]); self.assertIsNone(op.held)
        self.assertEqual(r.load(self.d/'source.json')['sha256'],r.sha(self.d/'reference.png'))


class ReferenceSuccessor(Fixture):
    fighter='sachiko'
    def test_same_guide_new_uuid_stronger_reference_floor_and_normal_matte(self):
        op=Fake(self.d); before=r.sha(self.d/'guide.png'); original=r.load(self.d/'reference-receipt.json')
        result=r.apply(self.root,self.f,op,timeout=5)
        self.assertEqual(result['action'],'matte'); self.assertNotEqual(result['prompt_id'],original['prompt_id']); self.assertEqual(op.sent,[result['prompt_id']])
        new=r.load(self.d/'reference-receipt.json'); self.assertEqual(new['identity'],original['identity']); self.assertEqual(before,r.sha(self.d/'guide.png'))
        self.assertEqual(r.load(next((self.d/'recover37').rglob('ram.json')))['floor'],86*r.GIB//10+1)


if __name__ == '__main__':
    unittest.main()
