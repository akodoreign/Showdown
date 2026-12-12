"""Independent CPU stages, one shared heavy worker. Review never owns a worker."""
from line import Line,ROOT,HOME,sha,atomic
from pathlib import Path
from ram_mode import reserve
import contextlib,subprocess,sys,time,threading,json,os,traceback

def plate(src,d):
 import numpy as np
 from PIL import Image
 from matte import isolate
 with Image.open(src) as im:rgba,receipt=isolate(np.asarray(im.convert('RGB')))
 atomic(d/'mask.json',json.dumps(receipt,indent=2))
 if not receipt['accepted']:raise ValueError(str(receipt['flags']))
 rgba[rgba[:,:,3]==0,:3]=255
 cut=Image.fromarray(rgba);cut=cut.crop(cut.getbbox());side=round(max(cut.size)/.87);canvas=Image.new('RGBA',(side,side),(255,255,255,0));canvas.paste(cut,((side-cut.width)//2,(side-cut.height)//2));canvas.save(d/'plate.png')
 atomic(d/'plate.sha',sha(d/'plate.png'))

@contextlib.contextmanager
def slot(j,s):
 import psutil
 q=HOME/'AppData/Local/hermes/cache/scratch/showdown-heavy-queue/heavyq.py';tag=f"line34-{j['id']}-{s}-{os.getpid()}";env=dict(os.environ,HEAVYQ_MAX_AGE_MIN='inf');cmd=[sys.executable,'-B',str(q)];subprocess.run(cmd+['acquire',tag,'--timeout-min','20'],check=True,env=env)
 try:
  for _ in range(40):
   if tag not in q.with_name('heavy.lock').read_text():raise RuntimeError('Lost heavy lock')
   if psutil.disk_usage(str(ROOT)).free<36*2**30:raise RuntimeError('Insufficient disk')
   if psutil.virtual_memory().available>=reserve(10*2**30) and not any((p.info['name'] or '').lower() in ('blender.exe','cargo.exe','nvcc.exe','rustc.exe') for p in psutil.process_iter(['name'])):break
   time.sleep(3)
  else:raise TimeoutError('Busy machine')
  yield
 finally:subprocess.run(cmd+['release',tag],check=True,env=env)

def work(s,j,d):
 if s in ('prepare','reference'):
  import reference_worker as ref
  if sha(j['bust'])!=j['bust_sha256'] or sha(j['reference'])!=j['art_sha256']:raise ValueError('Art changed')
  if s=='prepare':
   p=ref.prepare(j,d);atomic(d/'guide.sha',sha(p));return 'reference'
  with slot(j,s):p=ref.generate(j,d)
  atomic(d/'source.json',json.dumps({'path':str(p.resolve()),'sha256':sha(p)}));return 'matte'
 if s=='matte':
  p=json.loads((d/'source.json').read_text());src=Path(p['path']);assert src.resolve().is_relative_to(d.resolve()) and sha(src)==p['sha256'];plate(src,d);return 'shape'
 if s in ('shape','paint'):
  import bake_worker
  assert sha(d/'plate.png')==(d/'plate.sha').read_text()
  with slot(j,s):p=bake_worker.run(s,j,d)
  assert p.resolve()==(d/(s+'.glb')).resolve() and p.stat().st_size>0
  return 'paint' if s=='shape' else 'qa'
 import qa_worker
 if s=='qa':
  report=qa_worker.check(j,d)
  if report['status']!='pass':raise ValueError(str(report.get('issues','QA failed')))
  atomic(d/'checked.sha',sha(d/'paint.glb'));return 'noon'
 if s=='noon':
  assert sha(d/'paint.glb')==(d/'checked.sha').read_text()
  with slot(j,s):p=qa_worker.render(j,d)
  assert p.resolve()==(d/'noon.png').resolve();atomic(d/'board.sha',sha(p));return 'inspect'
 raise ValueError(s)

def step(l,stages,fn=work):
 for s in stages:
  j=l.claim(s)
  if not j:continue
  d=l.folder(j);d.mkdir(exist_ok=True,parents=True);print(j['fighter'],j['version'],s,flush=True)
  try:
   atomic(d/'job.json',json.dumps(j,indent=2));status=fn(s,j,d)
  except Exception as exc:
   atomic(d/('error-'+s+'.txt'),traceback.format_exc());l.finish(j,'hold',s+': '+str(exc)[:180]);return True
  l.finish(j,status);return True
 return False

def release(l,fighter,version,digest,board):
 with l.db() as c:
  row=c.execute("SELECT * FROM jobs WHERE fighter=? AND version=? AND status='inspect'",(fighter,version)).fetchone()
  if not row:raise ValueError('Not ready for visual signoff')
  j=dict(json.loads(row['spec']),id=row['id']);d=l.folder(j)
  if not (sha(d/'paint.glb')==digest==(d/'checked.sha').read_text() and sha(d/'noon.png')==board==(d/'board.sha').read_text()):raise ValueError('Review hashes changed')
  c.execute("UPDATE jobs SET status='running:release' WHERE id=?",(j['id'],))
 l.publish(j,d/'paint.glb',d/'noon.png')

def run():
 import msvcrt
 l=Line();guard=(l.root/'workers.lock').open('a+b');msvcrt.locking(guard.fileno(),msvcrt.LK_NBLCK,1)
 with l.db() as c:c.execute("UPDATE jobs SET note=status,status='hold' WHERE status LIKE 'running:%'")
 def loop(stages):
  while not (l.root/'STOP').exists():
   if not step(l,stages):time.sleep(2)
 threads=[threading.Thread(target=loop,args=(stages,),name=stages[0]) for stages in [['prepare'],['matte','qa'],['noon','paint','shape','reference']]]
 for t in threads:t.start()
 for t in threads:t.join()
if __name__=='__main__':
 if len(sys.argv)==1:run()
 elif sys.argv[1]=='release':release(Line(),sys.argv[2],int(sys.argv[3]),sys.argv[4],sys.argv[5])
