"""Offline acceptance for the Wan handoff. Run from any directory."""
from pathlib import Path
import hashlib, json, re
from PIL import Image, ImageStat

LANE = Path(__file__).resolve().parent
ROOT = LANE.parents[2]

def verify():
    shots = json.loads((LANE/'shots.json').read_text('utf8'))
    receipt = json.loads((LANE/'provenance.json').read_text('utf8'))
    assert len(shots) == len({s['name'] for s in shots}) == len({s['seed'] for s in shots}) == 6
    assert {s['name'] for s in shots} == set(receipt['plates'])
    seen = set()
    for s in shots:
        name = s['name']; assert re.fullmatch(r'lore_[a-z0-9_]+',name)
        assert s['length'] in (97,121) and s['width']==1280 and s['height']==704
        assert 'shortcut' in s['negative'].split(', ') and 'painterly' in s['prompt'].lower()
        p = (ROOT / s['image']).resolve()
        assert p.parent == LANE/'plates' and p.name == name+'.png' and not Path(s['image']).is_absolute()
        with Image.open(p) as im:
            im.load(); assert im.size==(1280,704) and im.mode=='RGB' and im.format=='PNG'
            luma=im.convert('L'); sig=ImageStat.Stat(luma).stddev[0]; h=luma.entropy()
            assert sig>18 and h>5.4, (name,sig,h)
        digest=hashlib.sha256(p.read_bytes()).hexdigest()
        assert digest==receipt['plates'][name]['sha256'] and digest not in seen
        seen.add(digest); assert receipt['plates'][name]['inputs']
        print(f'{name}: 1280x704 RGB, luma SD {sig:.1f}, entropy {h:.2f}, {digest[:12]}')
    assert set((LANE/'plates').glob('*.png'))=={ROOT/s['image'] for s in shots}
    docs=ROOT/'rust/docs/story-mode'; found={}
    for p in docs.rglob('*.md'):
        for n,line in enumerate(p.read_text('utf8').splitlines(),1):
            if '[WAN]' in line: found[f'{p.relative_to(docs).as_posix()}:{n}']=line.strip()
    assert found==receipt['literal_markers'], 'story marker list drifted; review the mapping'
    print(f'{len(seen)} unique plates; {len(found)} literal markers match.')

def verify_inputs(traveler):
    ledger=json.loads((LANE/'provenance.json').read_text('utf8'))
    roots={'showdown':ROOT,'traveler':traveler.resolve()}; sources=ledger['sources']
    assert set(sources)=={k for p in ledger['plates'].values() for k in p['inputs']}
    for source in sources.values():
        root=roots[source['root']]; path=(root/source['path']).resolve(); assert path.is_relative_to(root)
        assert hashlib.sha256(path.read_bytes()).hexdigest()==source['sha256'], path
    print(f'{len(sources)} original source hashes match.')

def verify_graph(renderer):
    # Import the real graph composer without calling main, HTTP or the GPU.
    import runpy
    compose=runpy.run_path(str(renderer))['build_graph']
    for s in json.loads((LANE/'shots.json').read_text('utf8')):
        filename=Path(s['image']).name; g=compose(s,filename)
        assert g['7']['inputs']['start_image']==['12',0] and g['12']['inputs']['image']==filename
        assert g['7']['inputs']['width']==1280 and g['7']['inputs']['height']==704 and g['7']['inputs']['length']==s['length']
        assert g['8']['inputs']['seed']==s['seed'] and g['8']['inputs']['negative']==['6',0] and g['6']['inputs']['text']==s['negative']
        assert g['5']['inputs']['text']==s['prompt'] and g['8']['inputs']['positive']==['5',0]
        assert g['11']['inputs']['filename_prefix']=='wan-batch/'+s['name'] and g['10']['inputs']['fps']==24
    print('All six real Wan graphs bind image, motion text, negative, seed, dimensions, length, cadence and output prefix (no submission).')

if __name__=='__main__':
    import argparse
    ap=argparse.ArgumentParser();ap.add_argument('--traveler',type=Path);ap.add_argument('--renderer',type=Path);args=ap.parse_args()
    verify()
    if args.traveler: verify_inputs(args.traveler)
    if args.renderer: verify_graph(args.renderer)
