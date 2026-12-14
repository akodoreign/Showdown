from pathlib import Path
import hashlib,json,sys,subprocess,concurrent.futures,tempfile
scripts=Path(__file__).resolve().parent
w=Path('work/mixamo-native');r=scripts.parents[1]/'art/True3d';rows=json.loads((r/'roster-receipt.json').read_text())['fighters']
titlemap={'Defeated':'take0.json','Capoeira':'capoeira-source.json'}
fresh='--fresh-source' in sys.argv[1:]
titles=[a for a in sys.argv[1:] if a not in ('--force','--fresh-source')] or ['Defeated','Capoeira','Jumping Down','Old Man Idle','Reaction','Sitting Laughing','Taunt','Sitting Clap']
hashes={f['id']:hashlib.sha256((r/f['file']).read_bytes()).hexdigest() for f in rows}
active=[]
for t in titles:
 slug=t.lower().replace(' ','-');source=w/'private'/titlemap.get(t,slug+'-source.json')
 if fresh or not source.exists():
  source.parent.mkdir(parents=True,exist_ok=True)
  with tempfile.TemporaryDirectory(dir=source.parent) as scratch:
   pending=Path(scratch)/source.name
   subprocess.run(['work/yosai-cervical/blender-runtime/blender.exe','-b','-noaudio','--python-exit-code','7','-P',str(scripts/'extract.py'),'--','C:/Users/akodo/Downloads/'+t+'.fbx',str(pending)],check=True,stdout=subprocess.DEVNULL)
   pending.replace(source)
 for f in rows:
  rig=r/f['file'];dst=w/'private'/slug/(f['id']+'.json');h=hashes[f['id']]
  if not fresh and '--force' not in sys.argv and dst.exists():
   with dst.open('rb') as stream: header=stream.read(2048)
   if ('"targetSha256":"'+h+'"').encode() in header:continue
  print('bake',t,f['id'],h[:8],flush=True);active.append((source,rig,dst,t))
def one(job):
 source,rig,dst,t=job
 dst.parent.mkdir(exist_ok=True);tmp=dst.with_suffix('.pending')
 subprocess.run(['C:/AI/comfy-3d/venv/Scripts/python.exe',str(scripts/'retarget.py'),str(source),str(rig),str(tmp),'--name',t],check=True)
 tmp.replace(dst)
with concurrent.futures.ThreadPoolExecutor(6)as pool:list(pool.map(one,active))
