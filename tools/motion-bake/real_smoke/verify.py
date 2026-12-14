"""Numerical witnesses independent of writer imports. Do not repair records here."""
import struct
import json
import hashlib
from pathlib import Path
import numpy as np
from scipy.spatial.transform import Rotation
from smoke import CANON, SOURCE_JOINTS, SIDES, FBX, SHA, labels_map, require

METRES = 3e-5
RADIANS = 3e-5


def array(value, shape, name):
    a = np.asarray(value)
    require(a.shape == shape and a.dtype.kind in 'ifu' and np.isfinite(a).all(), f'invalid {name}: expected finite {shape}')
    return a.astype(float)


def near(actual, expected, tol, label):
    err = float(np.max(np.abs(actual-expected)))
    require(err <= tol, f'{label}: max error {err:g} > {tol:g}')
    return err


def extraction(s):
    require((s['sourceName'],s['sourceSha256']) == (FBX.name,SHA), 'extraction source pin')
    require('mixamo.com' in s['action'], 'unexpected action')
    names = list(labels_map(s['names'], 'extraction', SOURCE_JOINTS))
    array(s['rest'], (len(names),3), 'source rest')
    t = array(s['times'], (66,), 'source times')
    near(t, np.arange(66)/60, 2e-6, 'source 60 Hz samples')
    f = array(s['frames'], (66,len(names)*7), 'source samples').reshape(66,len(names),7)
    near(np.linalg.norm(f[:,:,3:],axis=2), 1, 2e-6, 'source quaternion norm')
    lo, hi = array(s['sourceFrames'],(2,), 'source frames')
    fps = s['nativeFPS']; require(0<fps<=240 and abs((hi-lo)/fps-t[-1])<2e-6,'source duration/fps mismatch')
    h=f[:,names.index('Hips')]; require(np.ptp(h[:,1])>.01 and np.max((Rotation.from_quat(h[:,3:])*Rotation.from_quat(h[0,3:]).inv()).magnitude())>.1, 'static or wrong take: root rotation/translation')


def inverse_binds(raw, json_size, doc, index, count):
    def entry(table, key):
        require(type(key) is int and 0 <= key < len(table), 'invalid inverse bind index')
        return table[key]

    a = entry(doc['accessors'], index)
    v = entry(doc['bufferViews'], a['bufferView'])
    require((a['type'], a['componentType'], a['count'], v.get('byteStride', 64)) ==
            ('MAT4', 5126, count, 64) and 'sparse' not in a and not a.get('normalized'),
            'unsupported inverse binds')
    start = 20 + json_size
    require(start + 8 <= len(raw), 'missing GLB BIN chunk')
    chunk, kind = struct.unpack_from('<I4s', raw, start)
    buffers = doc['buffers']
    require(kind == b'BIN\0' and start + 8 + chunk <= len(raw) and buffers and
            v['buffer'] == 0 and 'uri' not in buffers[0], 'expected embedded inverse binds')
    base, size, offset = v.get('byteOffset', 0), v['byteLength'], a.get('byteOffset', 0)
    limit = buffers[0]['byteLength']
    require(all(type(x) is int and x >= 0 for x in (base, size, offset, limit)) and
            base % 4 == offset % 4 == 0 and offset + count * 64 <= size and
            base + size <= limit <= chunk, 'invalid inverse bind range')
    m = np.frombuffer(raw, '<f4', count=16*count, offset=start+8+base+offset)
    require(np.isfinite(m).all(), 'non-finite inverse binds')
    return m.reshape(-1, 4, 4).transpose(0, 2, 1)


def bind(t):
    raw=Path(t['path']).read_bytes()
    require(hashlib.sha256(raw).hexdigest()==t['sha256'],'target bytes changed')
    n=struct.unpack_from('<I',raw,12)[0]; d=json.loads(raw[20:20+n]); skin=d['skins'][0]; ids=skin['joints']
    labels=[d['nodes'][i]['name'] for i in ids]; require(labels==t['labels'],'skin label drift')
    names=list(labels_map(labels,'target')); parents={c:i for i,node in enumerate(d['nodes']) for c in node.get('children',[])}
    parent=[ids.index(parents[i]) if parents.get(i) in ids else -1 for i in ids]
    require(parent.count(-1)==1 and parent[names.index('Hips')]==-1 and all(p<i for i,p in enumerate(parent)), 'unsupported rig hierarchy')
    m = inverse_binds(raw, n, d, skin['inverseBindMatrices'], len(ids))
    return names, parent, np.linalg.inv(m.astype(float))


def record(s,t,r):
    require(r['format']=='showdown.native-motion.v1' and r['targetSha256']==t['sha256'],'format or target hash')
    source=dict(filename=s['sourceName'],sha256=s['sourceSha256'],action=s['action'],nativeFPS=s['nativeFPS'],sourceFrames=s['sourceFrames'])
    require(r['source']==source and r['clip']['name']==s['action'],'record source identity')
    times=s['times']; count=len(times)
    require(r['times']==times and r['clip']['duration']==times[-1],'record clock/duration')
    names,parent,binds=bind(t); loc=binds[:,:3,3]; orientation=Rotation.from_matrix(binds[:,:3,:3])
    expected = SOURCE_JOINTS if s['sourceSha256'] == SHA else CANON
    keys=list(labels_map(s['names'],'source',expected)); joints=len(names)
    rest=np.asarray(s['rest'])[[keys.index(n) for n in names]]
    f=np.asarray(s['frames']).reshape(count,len(keys),7)[:,[keys.index(n) for n in names]]
    h=names.index('Hips'); tracks=r['clip']['tracks']; labels=t['labels']
    require([tr['name'] for tr in tracks]==[n+'.quaternion' for n in labels]+[labels[h]+'.position'],'missing, duplicate, reordered or non-target track label')
    require(all(tr['times']==times for tr in tracks),'track clock')
    require([tr['type'] for tr in tracks]==['quaternion']*joints+['vector'],'track type')
    pos=array(tracks[-1]['values'],(count*3,), 'Hips.position').reshape(count,3)
    worlds=[]; world_pos=[]; max_rot=0.
    for i,tr in enumerate(tracks[:-1]):
        q=array(tr['values'],(count*4,),tr['name']).reshape(count,4)
        near(np.linalg.norm(q,axis=1),1,2e-6,tr['name']+' norm')
        require(np.min((q[1:]*q[:-1]).sum(axis=1))>=-1e-6,tr['name']+' sign discontinuity')
        p=parent[i]; rot=Rotation.from_quat(q)
        if p>=0:
            rot=worlds[p]*rot
            at=world_pos[p]+(worlds[p]*orientation[p].inv()).apply(loc[i]-loc[p])
        else: at=pos
        worlds.append(rot); world_pos.append(at)
        # The fixed bind alignment cancels in the world-space change from key 0.
        # The 6 analytic leg IK joints are explicitly not raw source rotations.
        if names[i] not in {side+part for side in SIDES for part in ('UpLeg','Leg','Foot')}:
            donor=Rotation.from_quat(f[:,i,3:]); expect=donor*donor[0].inv()
            max_rot=max(max_rot,near(((rot*rot[0].inv())*expect.inv()).magnitude(),0,RADIANS,tr['name']+' world delta'))

    legs=[[names.index(side+k) for k in ('UpLeg','Leg','Foot')] for side in SIDES]
    def lengths(points, chain): return np.linalg.norm(np.diff(points[chain],axis=0),axis=1)
    scale=np.mean([lengths(loc,c).sum()/lengths(rest,c).sum() for c in legs]); near(r['bindLegLength'],lengths(loc,legs[0]).sum(),METRES,'bind leg length')
    travel=(f[:,h,:3]-rest[h])*scale; travel[:,[0,2]]-=travel[0,[0,2]]
    near(array(r['rootTravel'],(count,3),'rootTravel'),travel,1.2e-6,'source rootTravel')
    # Reconstruct the required exported hip position from the FBX displacement,
    # target bind and the two ankle workspace constraints. Verify the actual track,
    # not merely the separate, uncorrected rootTravel metadata.
    base=loc[h]+travel; drop=np.zeros(count); constraints=[]
    ankle_error=0.
    for side,c in zip(SIDES,legs):
        u,k,e=c; require(parent[u]==h and parent[k]==u and parent[e]==k,side+' leg hierarchy')
        a,b=lengths(loc,c); reach=a+b-1e-5
        goal=loc[e]+(f[:,e,:3]-rest[e])*scale
        goal[:,[0,2]]-=(f[0,h,[0,2]]-rest[h,[0,2]])*scale
        near(array(r['feet'][side]['ankle'],(count,3),side+' ankle'),goal,1.2e-6,side+' ankle target')
        vec=world_pos[u]-goal; distance=np.linalg.norm(vec,axis=1)
        endpoint=world_pos[u]-vec/np.maximum(distance[:,None],1e-12)*np.clip(distance,abs(a-b)+1e-7,a+b-1e-7)[:,None]
        ankle_error=max(ankle_error,near(world_pos[e],endpoint,METRES,side+' FK ankle'))
        offset=(worlds[h]*orientation[h].inv()).apply(loc[u]-loc[h]); diff=base+offset-goal
        lateral=np.linalg.norm(diff[:,[0,2]],axis=1)
        dy=diff[:,1]-np.sqrt(np.maximum(0,reach**2-lateral**2))
        drop=np.maximum(drop,np.where((diff[:,1]>0)&(lateral<.93*reach),dy,0))
        constraints.append((offset,goal,reach))
    base[:,1]-=drop
    for _ in range(20):
        for offset,goal,reach in constraints:
            diff=base+offset-goal; d=np.linalg.norm(diff,axis=1); mask=d-reach>1e-7
            base[mask]-=diff[mask]*(1-reach/d[mask,None])
    hip_error=near(pos,base,METRES,'corrected Hips.position')
    return dict(samples=count,quaternionTracks=joints,maxWorldRotationErrorRad=max_rot,maxHipErrorM=hip_error,maxAnkleErrorM=ankle_error)


def compare(a,b):
    for x,y in zip(a['clip']['tracks'],b['clip']['tracks'],strict=True):
        require((x['name'],x['type'],x['times'])==(y['name'],y['type'],y['times']),'writer track mismatch')
        if x['type']=='vector': near(np.asarray(x['values']),y['values'],METRES,'writer hip difference')
        else:
            qa,qb=[Rotation.from_quat(np.reshape(v['values'],(-1,4))) for v in (x,y)]
            near((qa*qb.inv()).magnitude(),0,RADIANS,'writer '+x['name'])
