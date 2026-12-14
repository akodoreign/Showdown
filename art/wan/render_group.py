"""Run from repo root via py -3.11 art/wan/render_group.py flashbacks --pilot.
One exclusive group per invocation; --run submits, default only preflights.
"""
import argparse, json, subprocess, sys, time, urllib.request as http, os
from pathlib import Path
import psutil
from PIL import Image
root=Path(__file__).resolve().parents[2]
os.chdir(root)
a=argparse.ArgumentParser()
a.add_argument('group',choices=['flashbacks','locations','cards','menu'])
a.add_argument('--pilot',action='store_true'); a.add_argument('--run',action='store_true'); args=a.parse_args()
q=Path.home()/'AppData/Local/hermes/cache/scratch/showdown-heavy-queue/heavyq.py'
runner=Path('C:/AI/wan-batch/batch_while_asleep.py')
shots=json.loads((Path('art/wan')/args.group/'shots.json').read_text(encoding='utf-8-sig'))
assert shots and len({s['name'] for s in shots})==len(shots)
for s in shots:
    with Image.open(s['image']) as im:
        assert im.size==(1280,704) and s['length'] in (97,121) and s['prompt'] and isinstance(s['seed'],int)
        im.verify()
if args.pilot: shots=shots[:2]
out=Path('C:/AI/showdown-wan')/args.group
print('Preflight',args.group,len(shots),out,flush=True)
if not args.run: sys.exit(0)
def idle():
    with http.urlopen('http://127.0.0.1:8188/queue',timeout=20) as r: data=json.load(r)
    return not data['queue_running'] and not data['queue_pending']
def post(url,data):
    with http.urlopen(http.Request(url,json.dumps(data).encode(),{'Content-Type':'application/json'}),timeout=300) as r: print(url,r.status,flush=True)
def exclusive():
    if not idle() or any(p.info['name'].lower() in {'blender.exe','cargo.exe','rustc.exe','link.exe','nvcc.exe'} for p in psutil.process_iter(['name'])): raise RuntimeError('Other heavy work active; defer')
job='wan-'+args.group+'-'+str(os.getpid())
subprocess.run([sys.executable,str(q),'acquire',job,'--timeout-min','0'],check=True)
started=False
try:
    exclusive();out.mkdir(parents=True,exist_ok=True)
    manifest=out/('pilot.json' if args.pilot else 'group.json')
    manifest.write_text(json.dumps(shots,indent=2),encoding='utf8')
    started=True
    subprocess.run([sys.executable,str(runner),str(manifest),'--out',str(out),'--no-wake','--unload-wait','10'],check=True)
    report=json.loads((out/'batch-report.json').read_text())
    if report['skipped_all'] or report['failed'] or len(report['rendered'])!=len(shots): raise RuntimeError(str(report)[:900])
    for s in shots:
        if not any(f.stat().st_size>0 for f in out.glob(s['name']+'*.mp4')): raise RuntimeError('Missing MP4: '+s['name'])
finally:
    try:
        if started:
            for i in range(120):
                if idle(): break
                time.sleep(10)
            else: raise RuntimeError('Comfy still busy; retain lock for manual recovery')
            try: post('http://127.0.0.1:8188/free',{'unload_models':True,'free_memory':True})
            finally:
                time.sleep(8);post('http://127.0.0.1:18140/v1/load',{'model':'qwen4-35b-a3b'})
    finally:
        if not started or idle(): subprocess.run([sys.executable,str(q),'release',job],check=True)
