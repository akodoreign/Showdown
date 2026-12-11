from pathlib import Path
import os
for k in ['OMP_NUM_THREADS','OPENBLAS_NUM_THREADS','MKL_NUM_THREADS','NUMEXPR_NUM_THREADS']:os.environ[k]='1'
import sys,json,hashlib,time,concurrent.futures,types,contextlib
import numpy as np
scripts=Path(__file__).resolve().parent
w=Path('work/mixamo-native');p=w/'private';r=scripts.parents[1]/'art/True3d'
def key(d):
 # Compare evaluated rotations, translations, axes and sample times, in stable joint order.
 order=np.argsort(d['names']);f=np.array(d['frames']).reshape(len(d['times']),-1,7)[:,order];q=f[:,:,3:];q*=np.where(q[:,:,3:]<0,-1.,1.)
 h=hashlib.sha256();h.update('|'.join(np.array(d['names'])[order]).encode())
 for x in [d['times'],np.array(d['rest'])[order],f]:h.update(np.rint(np.array(x)*1e7).astype('<i8').tobytes())
 return h.hexdigest()
def fit(job):
 k,title,spec,targets=job;src=p/spec
 source=json.loads(src.read_bytes())
 compiled=compile((scripts/'retarget-vector.py').read_text().replace('source=json.loads(args.source.read_text())','source=preloaded_source'),str(scripts/'retarget-vector.py'),'exec')
 for id,rel in targets:
  rig=r/rel;dst=p/k/(id+'.json');dst.parent.mkdir(exist_ok=True);tmp=dst.with_suffix('.pack-in-progress')
  sys.argv=['retarget-vector',str(src),str(rig),str(tmp),'--name',title]
  exec(compiled,{'preloaded_source':source});tmp.replace(dst)
 return k
if __name__=='__main__':
 members=json.loads((p/'pack-index.json').read_bytes())['members'];canon={};entries={}
 for f in sorted(p.glob('*-source.json'),key=lambda q:('--'in q.name,str(q))):
  if '--'in f.name:continue
  d=json.loads(f.read_bytes());k=f.stem[:-7];canon.setdefault(key(d),k)
 canon.setdefault(key(json.loads((p/'take0.json').read_bytes())),'defeated')
 for item in members:
  if item.get('reference'):continue
  k=item['canonical'];src=p/(k+'-source.json')
  if not src.exists():continue
  if k not in entries:
   d=json.loads(src.read_bytes());sig=key(d);true=canon.setdefault(sig,k);entries[k]=(true,round(d['times'][-1],5),sig)
  true,dur,sig=entries[k];item['canonical']=true;item['seconds']=dur;item['motionSha256']=sig
 tmp=p/'pack-index.tmp';tmp.write_text(json.dumps({'members':members},indent=2));tmp.replace(p/'pack-index.json')
 jobs={}
 for e in members:
  if not e.get('reference') and '--'in e['canonical']:jobs[e['canonical']]=(Path(e['member']).stem,e['canonical']+'-source.json')
 if 'all' in sys.argv:
  for loose in json.loads((p/'standalone-index.json').read_bytes()):
   k=loose['canonical']
   if loose['reference'] or k in jobs:continue
   spec='take0.json' if k=='defeated' else k+'-source.json'
   if (p/spec).is_file():jobs[k]=(Path(loose['file']).stem,spec)
 else:
  if (p/'sheathing-sword-source.json').exists():jobs['sheathing-sword']=('Sheathing Sword','sheathing-sword-source.json')
 roster=json.loads((r/'roster-receipt.json').read_bytes())['fighters'];shas={f['id']:hashlib.sha256((r/f['file']).read_bytes()).hexdigest()for f in roster};todo=[]
 for k,(title,spec) in jobs.items():
  if not (p/spec).exists():continue
  stale=[]
  for f in roster:
   dest=p/k/(f['id']+'.json');expected=shas[f['id']]
   if dest.exists():
    with dest.open('rb')as fd:hdr=fd.read(1024)
    if ('"targetSha256":"'+expected+'"').encode()in hdr:continue
   stale.append((f['id'],f['file']))
  if stale:todo.append((k,title,spec,stale))
 order=['sheathing-sword','great-sword--great-sword-blocking','pro-longbow--standing-draw-arrow','lite-magic--standing-1h-magic-attack-01','action-adventure--idle']
 todo.sort(key=lambda j:(order.index(j[0]) if j[0]in order else 999,j[0]))
 print('unique jobs',len(jobs),'stale',len(todo),'targets',sum(len(t[3])for t in todo),flush=True)
 with concurrent.futures.ProcessPoolExecutor(max_workers=5)as pool:
  for slug in pool.map(fit,todo):print('ready',slug,flush=True)
