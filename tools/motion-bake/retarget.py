"""Bake a Blender extraction into standard Three.js skeletal tracks for one installed fighter."""
import argparse, hashlib, json, struct
from pathlib import Path
import numpy as np
from scipy.spatial.transform import Rotation as R
P=argparse.ArgumentParser();P.add_argument('source',type=Path);P.add_argument('rig',type=Path);P.add_argument('output',type=Path);P.add_argument('--name');args=P.parse_args()
source=json.loads(args.source.read_text());sname=source['names'];sl={n:i for i,n in enumerate(sname)}
sr=np.array(source['rest']);frames=np.array(source['frames']).reshape(-1,len(sr),7)
raw=args.rig.read_bytes();n=struct.unpack_from('<I',raw,12)[0];doc=json.loads(raw[20:20+n]);blob=raw[28+n:];skin=doc['skins'][0];nodes=doc['nodes'];ids=skin['joints'];names=[nodes[i]['name']for i in ids];idx={n:i for i,n in enumerate(names)}
def matrix_set(key):
 a=doc['accessors'][skin[key]];v=doc['bufferViews'][a['bufferView']]
 return np.frombuffer(blob,dtype='<f4',count=a['count']*16,offset=v.get('byteOffset',0)+a.get('byteOffset',0)).reshape(-1,4,4).transpose(0,2,1)
bind=np.linalg.inv(matrix_set('inverseBindMatrices'));tr=bind[:,:3,3];bind_rot=R.from_matrix(bind[:,:3,:3])
parent={c:i for i,node in enumerate(nodes)for c in node.get('children',[])}
parents=[ids.index(parent[i]) if parent.get(i) in ids else -1 for i in ids]
if any(p>=i for i,p in enumerate(parents)):raise ValueError('Target rig is not in parent-first joint order.')
def unit(x):
 l=np.linalg.norm(x);return x/max(l,1e-12)
def arm_basis(v,axis):
 y=unit(v);x=unit(np.cross(y,axis));z=np.cross(x,y);return R.from_matrix(np.stack([x,y,z],axis=1))
def swing(a,b):
 a,b=unit(a),unit(b);v=np.cross(a,b);c=np.clip(a@b,-1,1)
 if c<-.999999:
  pivot=np.eye(3)[np.argmin(abs(a))];return R.from_rotvec(np.pi*unit(np.cross(a,pivot)))
 return R.from_quat([*v,1+c])
headings={}
for side in ['Left','Right']:
 for chain in [['Shoulder','Arm','ForeArm','Hand','HandMiddle1','HandMiddle2','HandMiddle3','HandMiddle4'],['UpLeg','Leg','Foot','ToeBase']]+[['Hand'+d+str(k)for k in range(1,5)]for d in ['Thumb','Index','Ring','Pinky']]:
  for a,b in zip(chain,chain[1:]):headings[side+a]=side+b
for a,b in zip(['Hips','Spine','Spine1','Spine2','Neck'],['Spine','Spine1','Spine2','Neck','Head']):headings[a]=b
align={}
for name in names:
 child=headings.get(name)
 if name not in sl or not child or child not in sl or child not in idx:
  align[name]=R.identity();continue
 target=unit(tr[idx[child]]-tr[idx[name]]);src=unit(sr[sl[child]]-sr[sl[name]])
 axis=max(np.eye(3)[[2,1,0]],key=lambda ax:min(np.linalg.norm(np.cross(ax,target)),np.linalg.norm(np.cross(ax,src))))
 align[name]=arm_basis(src,axis)*arm_basis(target,axis).inv()
required=['Hips','Head']+[s+n for s in ('Left','Right')for n in ('UpLeg','Leg','Foot','ToeBase')]
for n in required:
 if n not in idx or n not in sl:raise ValueError('Missing required source/target joint '+n)
def lengths(rest,lookup,side):
 a,b,c=(rest[lookup[side+k]]for k in ('UpLeg','Leg','Foot'));return np.linalg.norm(b-a),np.linalg.norm(c-b)
scale=np.mean([sum(lengths(tr,idx,s))/sum(lengths(sr,sl,s))for s in ['Left','Right']])
timestamps=source['times'];duration=timestamps[-1];hip=idx['Hips'];hs=sl['Hips']
# Keep initial crouch, pitch, and vertical launch displacement. Locomotion begins at local X/Z zero.
shift=(frames[:,hs,:3]-sr[hs])*scale;shift[:,[0,2]]-=shift[0,[0,2]]
start_at=tr[hip]+shift;worldloc=[];localrots=[];contact={};targets={};feet={}
for side in ['Left','Right']:
 # The ankle and the toe contact the ground at different phases of a gait.
 for part in ['Foot','ToeBase']:
  key=side+part;sj=sl[key];delta=(frames[:,sj,:3]-sr[sj])*scale
  delta[:,[0,2]]-=((frames[0,hs,:3]-sr[hs])*scale)[[0,2]]
  targets[key]=tr[idx[key]]+delta
 leg=sum(lengths(sr,sl,side))
 a=frames[:,sl[side+'Foot'],1]-sr[sl[side+'Foot'],1];b=frames[:,sl[side+'ToeBase'],1]-sr[sl[side+'ToeBase'],1]
 # Rest surface is the floor datum, so clips that start airborne retain their opening clearance.
 clearance=np.minimum(a,b);vertical=np.abs(np.gradient(clearance,timestamps))
 contact[side]=(clearance<=.035*leg)&(vertical<=.95*leg)
 # A ledge jump can begin on an elevated support plane. Require a sustained
 # stationary opening placement on BOTH feet before treating it as a platform.
 opening=np.asarray(timestamps)<=.20
 platform=min(np.median(frames[opening,sl[s+'ToeBase'],1]-sr[sl[s+'ToeBase'],1]) for s in ['Left','Right'])
 elevated=np.zeros(len(frames),dtype=bool)
 if platform>.20*leg and all(np.ptp(frames[opening,sl[s+'ToeBase'],1])<.015*leg for s in ['Left','Right']):
  plane=np.median(clearance[opening]);near=(abs(clearance-plane)<.040*leg)&(vertical<.95*leg)
  # Elevated support belongs only to the plateau preceding departure.
  breaks=np.flatnonzero(abs(clearance-plane)>.07*leg)
  if len(breaks):near[breaks[0]:]=False
  elevated=near;contact[side]|=elevated
 feet[side]={'contact':contact[side].astype(int).tolist(),'elevatedSupport':elevated.astype(int).tolist(),'ankle':targets[side+'Foot'].round(6).tolist(),'toe':targets[side+'ToeBase'].round(6).tolist(),'clearance':(clearance*scale).round(6).tolist()}
for fi,frame in enumerate(frames):
 rot=[];pos=[]
 for j,name in enumerate(names):
  par=parents[j];r=(R.from_quat(frame[sl[name],3:])*align[name]) if name in sl else (rot[par] if par>=0 else R.identity())
  p=start_at[fi] if par<0 else pos[par]+rot[par].apply(tr[j]-tr[par])
  rot.append(r);pos.append(p)
 # Admit different leg lengths by lowering the pelvis only as far as required
 # to keep both source ankle trajectories within the target leg workspace.
 drop=0.
 for side in ['Left','Right']:
  upper=idx[side+'UpLeg'];leg=sum(lengths(tr,idx,side))-.00001
  diff=pos[upper]-targets[side+'Foot'][fi]
  if diff[1]>0 and np.hypot(diff[0],diff[2])<leg*.93:drop=max(drop,diff[1]-np.sqrt(max(0.,leg*leg-diff[0]**2-diff[2]**2)))
 if drop>0:
  for i in range(len(pos)):pos[i]=pos[i]-np.array([0.,drop,0.])
  start_at[fi,1]-=drop
 # Reclining actors extend their legs horizontally. A vertical pelvis
 # correction alone cannot restore those limbs to their source endpoints.
 correction=np.zeros(3)
 for iteration in range(20):
  largest=0.
  for side in ['Left','Right']:
   upper=idx[side+'UpLeg'];reach=sum(lengths(tr,idx,side))-.00001
   diff=pos[upper]+correction-targets[side+'Foot'][fi];distance=np.linalg.norm(diff)
   over=distance-reach
   if over>1.e-7:
    correction-=diff*(over/distance);largest=max(largest,over)
  if largest<=1.e-7:break
 if np.linalg.norm(correction)>0:
  for i in range(len(pos)):pos[i]=pos[i]+correction
  start_at[fi]+=correction
 # Preserve sampled source ankle placement as closely as each target's two rigid leg lengths permit.
 for side in ['Left','Right']:
  u,k,e=[idx[side+s]for s in ['UpLeg','Leg','Foot']];A=pos[u];goal=targets[side+'Foot'][fi];d=unit(goal-A);l1,l2=lengths(tr,idx,side)
  length=np.clip(np.linalg.norm(goal-A),abs(l1-l2)+1.e-7,l1+l2-1.e-7)
  pole=frame[sl[side+'Leg'],:3]-frame[sl[side+'UpLeg'],:3];perp=pole-d*(pole@d)
  if np.linalg.norm(perp)<1.e-5:perp=rot[u].apply([0.,0.,1.]);perp-=d*(perp@d)
  along=(l1*l1-l2*l2+length*length)/(2*length);K=A+along*d+np.sqrt(max(0,l1*l1-along*along))*unit(perp);E=A+length*d
  rot[u]=swing(rot[u].apply(tr[k]-tr[u]),K-A)*rot[u]
  rot[k]=swing(rot[k].apply(tr[e]-tr[k]),E-K)*rot[k]
  # Preserve the source toe heading while the ankle is spatially pinned.
  toe=idx[side+'ToeBase'];rot[e]=swing(rot[e].apply(tr[toe]-tr[e]),targets[side+'ToeBase'][fi]-goal)*rot[e]
 out=[]
 for j,r in enumerate(rot):
  par=parents[j];q=r*bind_rot[j]
  if par>=0:q=(rot[par]*bind_rot[par]).inv()*q
  out.append(q.as_quat())
 localrots.append(out)
localrots=np.asarray(localrots)
for i in range(1,len(frames)):
 opposite=(localrots[i]*localrots[i-1]).sum(1)<0;localrots[i,opposite]*=-1
tracks=[]
for i,name in enumerate(names):
 if name not in sl and name!='Hips':continue
 tracks.append(dict(name=name+'.quaternion',type='quaternion',times=timestamps,values=localrots[:,i].round(7).ravel().tolist()))
tracks.append(dict(name='Hips.position',type='vector',times=timestamps,values=start_at.round(7).ravel().tolist()))
out={'format':'showdown.native-motion.v1','source':{'filename':source['sourceName'],'sha256':source['sourceSha256'],'action':source['action'],'nativeFPS':source['nativeFPS'],'sourceFrames':source['sourceFrames']},'targetSha256':hashlib.sha256(raw).hexdigest(),'bindLegLength':float(sum(lengths(tr,idx,'Left'))),'clip':{'name':args.name or source['action'],'duration':duration,'tracks':tracks},'times':timestamps,'rootTravel':shift.round(6).tolist(),'feet':feet}
args.output.parent.mkdir(parents=True,exist_ok=True);args.output.write_text(json.dumps(out,separators=(',',':')))

