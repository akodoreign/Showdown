"""Rebuild Showdown's fighting meshes in the canonical garment bind space (meters)."""
import argparse
import io
import json
import os
import struct
from pathlib import Path

import numpy as np
from PIL import Image
import cv2
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components, dijkstra
from scipy.spatial import cKDTree
from scipy.interpolate import RBFInterpolator


ROOT = Path(__file__).resolve().parents[1]
ART = ROOT / "art" / "True3d"
FIGURES = json.loads((ROOT / "js" / "showdown-rig.json").read_text())["figures"]
BONES = ["pelvis","spine","chest","neck","head"] + [
    b+s for s in "RL" for b in ("upperArm","forearm","hand","grip","thigh","shin","foot")]
B = {name:i for i,name in enumerate(BONES)}
LONG = {"mitsue":("gendo",.500), "sayo":("shizue",.498), "katsuo":("yasurugi",.543)}


def original(key):
    b = (ART / key / f"{key}_base.glb").read_bytes()
    n = struct.unpack_from("<I", b, 12)[0]
    doc = json.loads(b[20:20+n])
    blob = memoryview(b)[28+n:]

    def view(i):
        v = doc["bufferViews"][i]
        start = v.get("byteOffset", 0)
        return blob[start:start+v["byteLength"]]

    def acc(i):
        a = doc["accessors"][i]
        n = {"VEC3": 3, "VEC2": 2, "SCALAR": 1}[a["type"]]
        dt = {5126: "<f4", 5125: "<u4", 5123: "<u2"}[a["componentType"]]
        return np.frombuffer(view(a["bufferView"]), dt, a["count"]*n, a.get("byteOffset", 0)).reshape(-1,n)

    p = doc["meshes"][0]["primitives"][0]
    mx = np.array(doc["nodes"][-1]["matrix"]).reshape(4,4).T
    xyz = acc(p["attributes"]["POSITION"]) @ mx[:3,:3].T + mx[:3,3]
    uv = acc(p["attributes"]["TEXCOORD_0"])
    return xyz, uv, acc(p["indices"]).reshape(-1,3), Image.open(io.BytesIO(view(doc["images"][0]["bufferView"]))).convert("RGB")


def unique(x):
    _, first, ids = np.unique(np.round(x, 6), axis=0, return_index=True, return_inverse=True)
    return x[first], ids.reshape(-1)


def components(nodes, edges):
    graph = coo_matrix((np.ones(len(edges), np.uint8), edges.T), shape=(len(nodes), len(nodes)))
    return connected_components(graph, directed=False)[1]


def slices(pos, faces, height):
    verts = pos[faces]
    ds = verts[:,:,1]-height
    mask = (ds.min(axis=1)<0)&(ds.max(axis=1)>=0)
    verts, ds = verts[mask], ds[mask]
    crossing = (ds<0) != (np.roll(ds,-1,axis=1)<0)
    a, b = verts[crossing], np.roll(verts,-1,axis=1)[crossing]
    pts = a+(b-a)*((height-a[:,1])/(b[:,1]-a[:,1]))[:,None]
    verts, ids = unique(pts)
    edges = ids.reshape(-1,2)
    parts = components(verts, edges)
    return sorted([verts[parts==i] for i in np.unique(parts)], key=lambda x:-len(x))


def compact(p, u, f):
    used, ix = np.unique(f, return_inverse=True)
    return p[used], u[used], ix.reshape(-1,3)


def clip(mesh, y, above):
    """Plane clip with interpolated UVs, retaining original winding and exact cut edges."""
    p,u,f = mesh
    a = np.column_stack((p,u))
    isin = (p[f,1] >= y) if above else (p[f,1] <= y)
    n = isin.sum(axis=1)
    tris = [a[f[n==3]]]
    for keep in (1,2):
        ff = f[n==keep]
        if not len(ff):
            continue
        pivot = np.argmax(isin[n==keep] if keep==1 else ~isin[n==keep], axis=1)
        i = np.arange(len(ff))
        A,C,D = (a[ff[i,(pivot+k)%3]] for k in (0,1,2))
        P = A+(C-A)*((y-A[:,1])/(C[:,1]-A[:,1]))[:,None]
        Q = A+(D-A)*((y-A[:,1])/(D[:,1]-A[:,1]))[:,None]
        tris.extend([np.stack(v,axis=1) for v in ([(A,P,Q)] if keep==1 else [(P,C,D),(P,D,Q)])])
    vertices, ix = unique(np.concatenate(tris).reshape(-1,5))
    return vertices[:,:3], vertices[:,3:], ix.reshape(-1,3)


def split(mesh):
    p,u,f = mesh
    welded,ids = unique(p)
    parts = components(welded,ids[f[:,[0,1,1,2,2,0]]].reshape(-1,2))[ids[f[:,0]]]
    return [compact(p,u,f[parts==i]) for i in np.unique(parts)]


def boundary(mesh, y):
    p,_,f=mesh
    w,ids=unique(p)
    edges = ids[f[:,[0,1,1,2,2,0]]].reshape(-1,2)
    e,c = np.unique(np.sort(edges,axis=1),axis=0,return_counts=True)
    e = e[(c==1)&(np.abs(w[e,1]-y).max(axis=1)<2e-6)]
    adj = {}
    for a,b in e:
        adj.setdefault(a,[]).append(b); adj.setdefault(b,[]).append(a)
    loops=[]
    while adj:
        start=next(iter(adj)); v=start; prev=-1; seq=[]
        while v in adj:
            seq.append(v); links=adj.pop(v)
            opts=[x for x in links if x!=prev and x in adj]
            if not opts: break
            prev,v=v,opts[0]
        if len(seq)>5: loops.append(w[seq])
    return sorted(loops,key=lambda r:-len(r))


def orient(r):
    # Counterclockwise in the x/z drawing plane, beginning at its rightmost point.
    if np.sum(r[:,0]*np.roll(r[:,2],-1)-r[:,2]*np.roll(r[:,0],-1))<0: r=r[::-1]
    return np.roll(r,-np.argmax(r[:,0]),axis=0)


def fractions(r):
    d=np.linalg.norm(np.roll(r,-1,axis=0)-r,axis=1)
    return np.r_[0,np.cumsum(d)]/max(d.sum(),1e-12)


def sample_ring(r,t):
    f=fractions(r)
    return np.column_stack([np.interp(t,f,np.r_[r[:,a],r[0,a]]) for a in range(3)])


def bridge(bottom,top):
    """Zipper closed loops of unequal resolution without resampling either boundary."""
    bot,top=orient(bottom),orient(top)
    # Anchor both perimeters to the same direction rather than to different folded tips.
    b0,t0=bot[:,[0,2]].mean(0),top[:,[0,2]].mean(0)
    vec=(bot[0,[0,2]]-b0); rays=top[:,[0,2]]-t0
    top=np.roll(top,-np.argmax((rays@vec)/(np.linalg.norm(rays,axis=1)+1e-10)),axis=0)
    n,m=len(bot),len(top); bs,ts=fractions(bot),fractions(top); f=[]; i=j=0
    while i<n or j<m:
        if j==m or (i<n and bs[i+1]<=ts[j+1]):
            f.append([i%n,n+j%m,(i+1)%n]); i+=1
        else:
            f.append([i%n,n+j%m,n+(j+1)%m]); j+=1
    p=np.vstack((bot,top))
    return p,np.zeros((len(p),2)),np.array(f)


def unit_bounds(r, a):
    return .5*(r[:,a].max()+r[:,a].min())


def skin_tint(im,p,u,h):
    m=(p[:,1]>.22*h)&(p[:,1]<.28*h)
    rgb=np.asarray(im)[(u[m,1]*im.height).astype(int)%im.height,(u[m,0]*im.width).astype(int)%im.width]
    return np.median(rgb,axis=0)


def hair_tint(im, p, uv, h):
    sel=(p[:,1]>.87*h)&(p[:,1]<.95*h)&(p[:,2]<np.median(p[:,2]))
    rgb=np.asarray(im)[(uv[sel,1]*im.height).astype(int)%im.height,(uv[sel,0]*im.width).astype(int)%im.width]
    return np.median(rgb,axis=0)


def locks(r, key, h, kind):
    # Rebuild from the actual scalp cut, not from a UV/brightness mask on the fused torso.
    r=orient(r)
    x,z=r[:,0],r[:,2]; cx,cz=unit_bounds(r,0),unit_bounds(r,2)
    lateral=(x-cx)/(np.ptp(x)/2+1e-8)
    depth=(z-cz)/(np.ptp(z)/2+1e-8)
    rear=kind=="mane"
    y0=r[0,1]
    end=(LONG[key][1] if rear else {"sayo":.70,"katsuo":.64,"mitsue":.71}[key])*h
    ribs={"mitsue":5,"sayo":6,"katsuo":4}[key] if rear else 2
    phase=lateral*ribs*np.pi
    layers=[r]
    for t in np.linspace(.035,.995,26):
        taper=1-((.18 if key=="sayo" else .025) if rear else .88)*t**3
        swing=(.006 if key=="sayo" else .002)*h*np.sin(3*t+phase*.14)*t
        spread={"sayo":.16,"mitsue":.28,"katsuo":.18}[key] if rear else 0
        xx=cx+(x-cx)*taper*(1+spread*np.sin(t*np.pi/2))+swing
        if not rear: xx+=np.sign(cx)*.015*h*t
        zz=cz+(z-cz)*(1-.68*t)+(-1 if rear else 1)*h*((.046 if rear else .024)*np.sin(np.pi*t/2))
        zz+=h*(.0011*np.sin(phase+2*t)+.0004*np.cos(phase*2.7))*np.sin(t*np.pi/2)
        if rear:
            cut=.104*np.exp(-(lateral/.38)**2) if key in ("mitsue","katsuo") else .065*np.abs(lateral)**1.4
            cut+=.039*(1-np.abs(np.sin(phase*.80+np.cos(phase*.19))))+.016*np.abs(depth)
        else: cut=.021*np.abs(lateral)
        yy=y0+(end-y0)*t+h*t**2.5*cut
        layers.append(np.column_stack((xx,yy,zz)))
    # Retain exact strip correspondence down a lock even where the outline is deeply concave.
    n=len(r); p=np.vstack(layers); f=[]
    for j in range(len(layers)-1):
        a=np.arange(n)+j*n; b=np.roll(a,-1)
        f.extend((np.column_stack((a,b,a+n)),np.column_stack((b,b+n,a+n))))
    # Close the thin ends into individual tapered strands rather than leaving an open cut.
    center=p[-n:].mean(axis=0); center[1]-=.002*h
    tip=np.arange(len(p)-n,len(p))
    f.append(np.column_stack((tip,np.roll(tip,-1),np.full(n,len(p)))))
    tex=np.column_stack((np.tile(.5+.5*lateral,len(layers)),np.repeat(np.linspace(0,1,len(layers)),n)))
    return np.vstack((p,center)),np.vstack((tex,[.5,.5])),np.vstack(f)


def crown_locks(src,key):
    p,_,f,_=src;h=FIGURES[key]["height"];low=FIGURES[key]["joints"]["head"][1]/h-.005
    U=np.linspace(-1,1,57); levels=np.linspace(low,.995,24); profiles=[]
    for level in levels:
        rings=slices(p/h,f,level)
        rear=[r for r in rings if r[:,0].min()<0<r[:,0].max()]
        if not rear:rear=rings[:1]
        # A detached inner scalp island can sit behind the *centroid* of the
        # outer mane. Use its outermost surface: selecting that island cuts a band out of the crown.
        r=min(rear,key=lambda a:a[:,2].min()); mid=unit_bounds(r,0); radius=np.ptp(r[:,0])*.5
        x=mid+radius*U
        z=np.array([np.min(r[np.argsort(np.abs(r[:,0]-a))[:max(3,len(r)//28)],2]) for a in x])
        z=np.convolve(np.pad(z,2,mode="edge"),[.09,.22,.38,.22,.09],"valid")
        # Turn the two outermost locks over the actual side contour instead of ending in a rear-facing plane.
        z+=(np.abs(U)**8)*.026
        profiles.append((mid,radius,z))
    mids,rads,zs=zip(*profiles)
    roots=np.linspace(-.97,.97,17 if key=="sayo" else 15)
    pieces=[]
    for n,root in enumerate(roots):
        ytop=.979+.011*np.cos(n*1.77)
        end=LONG[key][1]+.015*np.sin(n*2.39)+(.05*abs(root)**1.4 if key=="sayo" else .067*np.exp(-(root/.40)**2))
        # A lens-shaped lock has a convex highlight on both faces and closes to a small tapered point.
        yline=np.linspace(ytop,end,47); phase=np.arange(12)*2*np.pi/12
        rows=[];uv=[]
        for i,y in enumerate(yline):
            t=i/(len(yline)-1); q=max(y,low); k=min(len(levels)-2,max(0,np.searchsorted(levels,q)-1))
            frac=np.clip((q-levels[k])/(levels[k+1]-levels[k]),0,1)
            mid=mids[k]*(1-frac)+mids[k+1]*frac
            width=rads[k]*(1-frac)+rads[k+1]*frac
            down=max(0,(low-y)/(low-end))
            spread={"sayo":.12,"mitsue":.27,"katsuo":.12}[key]
            width*=1+spread*np.sin(down*np.pi*.67)
            track=root+.034*np.sin(np.pi*t)*np.sin(2.4+n*1.85+1.7*t)
            half=(1.68/(len(roots)-1))*(.10+.90*smooth(t,0,.085))*(1-.945*smooth(t,.79,1))
            us=track+half*np.cos(phase)
            xp=mid+width*us
            rearz=np.interp(np.clip(us,-1,1),U,zs[k])*(1-frac)+np.interp(np.clip(us,-1,1),U,zs[k+1])*frac
            offset=.002+.003*(.5+.5*np.cos(n*2.84))+.0045*np.sin(phase)
            zp=rearz-offset-(.047 if key!="katsuo" else .064)*np.sin(down*np.pi*.55)
            # At the apex each root emerges from inside the crown; no shared horizontal material cut.
            zp+=.012*(1-smooth(t,0,.04))
            rows.append(np.column_stack((xp,np.full(len(us),y),zp))*h)
            uv.extend(zip(np.full(len(us),(n+.5)/len(roots))+.38*np.cos(phase)/len(roots),np.full(len(us),t)))
        xyz=np.vstack(rows); tris=[]; m=len(phase)
        for i in range(len(rows)-1):
            a=np.arange(m)+m*i;b=np.roll(a,-1)
            tris.extend((np.column_stack((a,b,a+m)),np.column_stack((b,b+m,a+m))))
        # phi=pi/2 is on the outside (-Z); winding follows the x/z coordinate system.
        faces=np.vstack(tris)[:,::-1]
        pieces.append(((xyz,np.array(uv),faces),"veil"))
    return pieces


def rebuild_long(key, src):
    p,uv,f,im=src; h=FIGURES[key]["height"]; joints=FIGURES[key]["joints"]
    donor=LONG[key][0]; dp,du,df,dm=original(donor); dh=FIGURES[donor]["height"]
    low=.65*h; high=joints["head"][1]-.005*h
    chunks=split(clip((p,uv,f),low,False))
    chunks=[m for m in chunks if m[0][:,1].min()<.05*h or np.abs(m[0][:,0]).max()>.185*h]
    base=[(m,"original") for m in chunks]
    cuffs=sorted([r for m in chunks for r in boundary(m,low) if np.ptp(r[:,0])>.017*h],key=lambda r:unit_bounds(r,0))
    if len(cuffs)!=3: raise ValueError(f"{key}: expected both arms and a waist, got {len(cuffs)}")
    head=clip((p,uv,f),high,True)
    roots=boundary(head,high)
    neck=min([r for r in roots if r[:,0].min()<0<r[:,0].max()],key=lambda r:-unit_bounds(r,2))
    base.append((head,"original"))
    lo=.65*dh
    hi=FIGURES[donor]["joints"]["head"][1]-.007*dh
    mid=clip(clip((dp,du,df),lo,True),hi,False)
    mid=max(split(mid),key=lambda m:len(m[2]))
    rings=sorted([r for r in boundary(mid,lo) if np.ptp(r[:,0])>.017*dh],key=lambda r:unit_bounds(r,0))
    top=max(boundary(mid,hi), key=lambda r:np.ptp(r[:,0]))
    if len(rings)!=3: raise ValueError(f"{donor}: wrong number of donor cuffs")
    guide_from=[];guide_to=[]
    topfit=neck.copy()
    if key=="katsuo":
        # His rear hair meets his nape at the cut. Only expand the join at the hairline, not the entire neck.
        topfit[:,0]*=.69
        topfit[:,2]=np.maximum(topfit[:,2],-.041*h)
    ys=[low+.007*h]*3+[high-.007*h]
    for source,dest,level in zip(rings+[top],cuffs+[topfit],ys):
        t=np.arange(12)/12
        a,b=sample_ring(orient(source),t),sample_ring(orient(dest),t)
        b[:,1]=level
        guide_from.extend(a);guide_to.extend(b)
    for name in ("chest","upperArmR","upperArmL"):
        a=np.array(FIGURES[donor]["joints"][name]); b=np.array(joints[name])
        guide_from.append(a);guide_to.append(b)
    deform=RBFInterpolator(np.array(guide_from)/dh,np.array(guide_to)/h,kernel="thin_plate_spline",smoothing=.00008)
    warp=lambda x:deform(x/dh)*h
    base.append(((warp(mid[0]),mid[1],mid[2]),"core"))
    for a,b in zip(cuffs,rings): base.append((bridge(a,warp(b)),"join"))
    base.append((bridge(warp(top),neck),"join"))
    for r in roots:
        if r is neck: continue
        if np.ptp(r[:,0])>.012*h:
            base.append((locks(r,key,h,"mane" if unit_bounds(r,2)<unit_bounds(neck,2) else "fringe"),"hair"))
    if key=="katsuo":
        # Follow the full posterior arc of the fused nape (including its two large lateral locks).
        r=orient(neck); r=np.roll(r,-np.argmax(r[:,2]),axis=0)
        rear=r[:,2] < unit_bounds(neck,2)+.010*h
        runs=np.split(np.flatnonzero(rear),np.flatnonzero(np.diff(np.flatnonzero(rear))!=1)+1)
        arc=r[max(runs,key=len)]
        inner=arc[-2:0:-1].copy();inner[:,0]*=.89;inner[:,2]+=.012*h
        r=np.vstack((arc,inner))
        base.append((locks(r,key,h,"mane"),"hair"))
    base.extend(crown_locks(src,key))
    tint=skin_tint(im,p,uv,h); dt=skin_tint(dm,dp,du,dh)
    dm=Image.fromarray(np.uint8(np.clip(np.asarray(dm)*(tint/np.maximum(dt,1)),0,255)))
    return base, {"original":im,"core":dm}, tint, hair_tint(im,p,uv,h)


def smooth(x,a,b):
    t=np.clip((x-a)/(b-a),0,1)
    return t*t*(3-2*t)


def graph_data(p,f):
    e=np.unique(np.sort(f[:,[0,1,1,2,2,0]].reshape(-1,2),axis=1),axis=0)
    e=e[e[:,0]!=e[:,1]]
    d=np.linalg.norm(p[e[:,0]]-p[e[:,1]],axis=1)
    graph=coo_matrix((np.r_[d,d],np.vstack((e,e[:,::-1])).T),shape=(len(p),len(p))).tocsr()
    return graph


def arm_partition(p,f,h,j):
    # Seed *branches*, not individual triangles nearest the wrist (which can be touching the hip).
    graph=graph_data(p,f); y=p[:,1]; x=p[:,0]-j["pelvis"][0]
    shoulder=j["upperArmL"][1]; cutoff=shoulder-.15*h
    arm=np.zeros(len(x),bool)
    for level in np.linspace(cutoff,shoulder-.022*h,10):
        half=f[(y[f]<level).all(axis=1)]
        labs=components(p,half[:,[0,1,1,2,2,0]].reshape(-1,2))
        ids,counts=np.unique(labs[half[:,0]],return_counts=True)
        branches=[]
        for label in ids[counts>160]:
            sel=labs==label
            if y[sel].min()>.30*h and np.abs(x[sel]).max()>.17*h and np.ptp(x[sel])>.055*h:
                branches.append(sel)
        if len(branches)<2:continue
        cutoff=level; arm=np.logical_or.reduce(branches)
    # Include the cap of each deltoid; leave the underarm to the intrinsic surface solve.
    for s,sign in (("R",-1),("L",1)):
        a=j["upperArm"+s]; e=j["forearm"+s]
        t=np.clip((a[1]-y)/(a[1]-e[1]),0,1)
        axis=a[0]+(e[0]-a[0])*t
        arm|=(sign*(p[:,0]-axis)>.008*h)&(y>cutoff)&(y<a[1]+.016*h)&(np.abs(p[:,2]-(a[2]+(e[2]-a[2])*t))<.055*h)
    torso=((y<cutoff)&~arm) | (np.abs(x)<.053*h) | (y>shoulder+.037*h)
    torso|=(y>cutoff)&(y<shoulder-.018*h)&(np.abs(x)<np.abs(j["upperArmL"][0]-j["pelvis"][0])*.65)
    da=dijkstra(graph,directed=False,indices=np.flatnonzero(arm&~torso),min_only=True)
    dt=dijkstra(graph,directed=False,indices=np.flatnonzero(torso),min_only=True)
    fallback=(np.abs(x)>.15*h)&(y>.38*h)&(y<shoulder)
    usable=np.isfinite(da)|np.isfinite(dt)
    delta=np.zeros(len(y))
    delta[usable]=np.minimum(dt[usable],h)-np.minimum(da[usable],h)
    influence=smooth(delta,-.10*h,.10*h)
    influence[~usable]=fallback[~usable]
    # Diffuse on the welded skin, not across the close-but-separate arm and rib
    # surfaces. This rounds the geodesic cut locus under the deltoid.
    avg=graph.copy();avg.data=1/np.maximum(avg.data,.001*h)
    inv=1/np.maximum(np.asarray(avg.sum(axis=1)).ravel(),1)
    free=(influence>.0001)&(influence<.9999)
    for _ in range(10):
        mean=(avg@influence)*inv
        influence[free]=.52*influence[free]+.48*mean[free]
    return influence


def get_weights(p,f,key,hair):
    j={n:np.array(v) for n,v in FIGURES[key]["joints"].items()};h=FIGURES[key]["height"]
    q,ids=unique(p); ff=ids[f]; x=q[:,0]; y=q[:,1]; hflag=np.zeros(len(q),bool);hflag[ids[hair]]=True
    arm=arm_partition(q,ff,h,j); arm[hflag]=0
    w=np.zeros((len(q),len(BONES)))
    lower=1-smooth(y,j["pelvis"][1]-.065*h,j["pelvis"][1]+.030*h)
    inner=1-smooth(np.abs(x-j["pelvis"][0]),.010*h,.082*h)
    lower*=1-.76*inner*smooth(y,j["pelvis"][1]-.210*h,j["pelvis"][1]-.045*h)
    head=smooth(y,j["neck"][1]+.002*h,j["head"][1]+.002*h)
    neck=smooth(y,j["neck"][1]-.028*h,j["neck"][1]+.017*h)*(1-head)
    shoulder=(1-arm)*(1-lower)*(1-head-neck)
    pelvis=1-smooth(y,j["spine"][1]-.045*h,j["spine"][1]+.015*h)
    chest=smooth(y,j["spine"][1]-.011*h,j["chest"][1]-.02*h)
    w[:,B["head"]]=head*(1-arm); w[:,B["neck"]]=neck*(1-arm)
    w[:,B["pelvis"]]=shoulder*pelvis
    w[:,B["spine"]]=shoulder*(1-pelvis)*(1-chest);w[:,B["chest"]]=shoulder*(1-pelvis)*chest
    # The crotch transitions continuously through the pelvis; legs below it never share opposite knee weights.
    across=.004*h+.083*h*smooth(y,j["pelvis"][1]-.222*h,j["pelvis"][1]-.052*h)
    left=smooth(x,j["pelvis"][0]-across,j["pelvis"][0]+across)
    for s,side in (("R",1-left),("L",left)):
        leg=lower*(1-arm)*side
        shin=1-smooth(y,j["shin"+s][1]-.051*h,j["shin"+s][1]+.045*h)
        foot=1-smooth(y,j["foot"+s][1]-.018*h,j["foot"+s][1]+.040*h)
        w[:,B["thigh"+s]]=leg*(1-shin);w[:,B["shin"+s]]=leg*shin*(1-foot);w[:,B["foot"+s]]=leg*shin*foot
        a,e,b,g=[j[n+s] for n in ("upperArm","forearm","hand","grip")]
        proj=lambda u,v:((q-u)@(v-u))/np.dot(v-u,v-u)
        elbow=smooth(proj(a,e),.78,1.22); wrist=smooth(proj(e,b),.82,1.18); grip=smooth(proj(b,g),.65,1.4)
        branch=arm*((x<j["pelvis"][0]) if s=="R" else (x>=j["pelvis"][0]))
        w[:,B["upperArm"+s]]=branch*(1-elbow);w[:,B["forearm"+s]]=branch*elbow*(1-wrist)
        w[:,B["hand"+s]]=branch*elbow*wrist*(1-grip);w[:,B["grip"+s]]=branch*elbow*wrist*grip
    # Long locks have their own surface, never accept limb weights. Keep the roots together with the scalp.
    if hflag.any():
        headshare=smooth(y,j["chest"][1]-.01*h,j["head"][1]-.007*h)
        spine=smooth(y,j["pelvis"][1],j["chest"][1]-.02*h)
        w[hflag]=0
        for n,val in [("head",headshare),("chest",(1-headshare)*spine),("spine",(1-headshare)*(1-spine))]:
            w[hflag,B[n]]=val[hflag]
    return w[ids],arm[ids]


def flatten(parts):
    pp=[];uu=[];ff=[];tags=[]; off=0
    for (p,u,f),tag in parts:
        pp.append(p);uu.append(u);ff.append(f+off);tags.extend([tag]*len(f));off+=len(p)
    return np.vstack(pp),np.vstack(uu),np.vstack(ff),np.array(tags)


def fabric():
    # Two overlapping muslin strips; their shallow alternating ridges read in closeups from either side.
    z,x=np.mgrid[:256,:256]/256
    seam=(z+.065*np.sin(2*np.pi*x)+.030*np.sin(4*np.pi*x))%1
    tone=222-32*np.exp(-((seam-.86)/.045)**2)+9*np.exp(-((seam-.76)/.065)**2)
    tone+=2.1*np.sin(x*2*np.pi*71)*np.sin(z*2*np.pi*61)+3*np.sin(2*np.pi*seam)
    return Image.fromarray(np.uint8(np.clip(np.stack((tone+7,tone+3,tone-4),axis=-1),0,255)))


def wrap_field(p,arm,key):
    h=FIGURES[key]["height"];j=FIGURES[key]["joints"]
    chest=j["chest"][1]/h; hip=j["pelvis"][1]/h
    # A continuous opaque base even where the original single-view texture guessed incorrectly at the rear.
    top=chest+.051; rib=chest-.065
    waist=hip+.054; hem=hip-.129
    hem=min(hem,{"haruki":.316,"tamotsu":.360}.get(key,hem))
    if key in ("haruki","rensei","tamotsu","mitsue"): rib=waist-.004
    y=p[:,1]/h
    upper=np.minimum(y-rib,top-y)
    lower=np.minimum(y-hem,waist-y)
    field=np.minimum(np.maximum(upper,lower),(.47-arm)*.13)
    center_z=np.interp(p[:,1],[j[n][1] for n in ("pelvis","chest")],[j[n][2] for n in ("pelvis","chest")])
    ang=np.arctan2(p[:,0]-j["pelvis"][0],p[:,2]-center_z)/(2*np.pi)+.5
    u=np.c_[ang,p[:,1]/h*42+.13*np.sin(ang*2*np.pi)]
    return field,u,waist,hem


def partition_fabric(p,u,f,tags,w,arm,key):
    h=FIGURES[key]["height"]
    field,_,waist,hem=wrap_field(p,arm,key)
    attrs=np.column_stack((p,u,w,arm))
    inn=field[f]>=0
    n=inn.sum(axis=1)
    chunks=[];labels=[]
    keep_hair=np.isin(tags,["hair","veil"])
    for mask,inside in [((n==0)|keep_hair,False),((n==3)&~keep_hair,True)]:
        chunks.append(attrs[f[mask]])
        labels.extend(np.where((p[f[mask],1].mean(axis=1)>waist*h)&inside,"wrap",
                               "shorts" if inside else tags[mask]))
    for count in (1,2):
        cut=(n==count)&~keep_hair
        faces=f[cut];original=tags[cut]
        pivot=np.argmax(inn[cut] if count==1 else ~inn[cut],axis=1)
        i=np.arange(len(faces)); ia,ib,ic=(faces[i,(pivot+k)%3] for k in (0,1,2))
        A,X,Y=attrs[ia],attrs[ib],attrs[ic]
        def cross(v,at):
            return A+(at-A)*(field[ia]/(field[ia]-field[v]))[:,None]
        P,Q=cross(ib,X),cross(ic,Y)
        for tri,inside in [((A,P,Q),count==1),((P,X,Y),count==2),((P,Y,Q),count==2)]:
            t=np.stack(tri,axis=1);chunks.append(t)
            labels.extend(np.where((t[:,:,1].mean(axis=1)>waist*h)&inside,"wrap","shorts" if inside else original))
    vertices,idx=unique(np.concatenate(chunks).reshape(-1,attrs.shape[1]))
    pp=vertices[:,:3];ww=vertices[:,5:-1]
    return pp,vertices[:,3:5],idx.reshape(-1,3),np.array(labels),ww,vertices[:,-1]


def sample_rgb(im,uv):
    im=np.asarray(im);y,x=im.shape[:2]
    return im[np.clip(np.int32(uv[:,1]*y),0,y-1),np.clip(np.int32(uv[:,0]*x),0,x-1)].astype(float)


def srgb_linear(rgb):
    c=np.clip(rgb/255,0,1)
    return np.where(c<=.04045,c/12.92,((c+.055)/1.055)**2.4)


def clean_crown(key,src):
    # The generator projected flesh-coloured flecks onto the backs of these three
    # short haircuts. Work only on their rear scalp or crown; keep the face's 4K UVs.
    palettes={"gendo":[37,44,46],"haruki":[87,47,37],"shogen":[155,151,145]}
    if key not in palettes:return src[-1]
    p,u,f,im=src; centers=p[f].mean(axis=1); h=FIGURES[key]["height"];j=FIGURES[key]["joints"]
    y=centers[:,1]/h;z=(centers[:,2]-j["head"][2])/h
    area=(y>.963)|((y>j["head"][1]/h+.026)&(z<-.014))
    triangles=np.rint(u*np.array([im.width-1,im.height-1])).astype(np.int32)[f[area]]
    mask=np.zeros((im.height,im.width),np.uint8)
    for tri in triangles:cv2.fillConvexPoly(mask,tri,255)
    mask=cv2.dilate(mask,np.ones((3,3),np.uint8)).astype(bool)
    a=np.asarray(im).copy();rgb=a[mask].astype(float)
    lum=rgb@np.array([.30,.58,.12]); red=rgb[:,0]-rgb[:,2]
    blend=(smooth(lum,70,130) if key=="gendo" else smooth(red,27,64) if key=="shogen" else smooth(lum,84,161))
    if key=="haruki":blend*=1-smooth(rgb[:,0]-2*rgb[:,1],.01,30)
    tone=np.clip(.76+lum[:,None]/400,.84,1.22)*np.array(palettes[key])
    a[mask]=np.uint8(np.clip(rgb*(1-blend[:,None])+tone*blend[:,None],0,255))
    return Image.fromarray(a)


def tones(key,src,p,u,f,tags,images,tint,hairtint):
    """Keep authored faces, marks and scalp detail. Paint clean limb albedo independently of UV islands."""
    h=FIGURES[key]["height"];j=FIGURES[key]["joints"]; normy=p[:,1]/h
    px=np.abs(p[:,0]-j["pelvis"][0])/h
    original=p[f].mean(axis=1)
    high=j["head"][1]/h-.014
    # Short ponytails below the nape stay on their original atlas.
    actual_head=(original[:,1]/h>=high)
    if key=="chihaya":
        actual_head|=(original[:,1]/h>.711)&(original[:,2]<j["neck"][2]-.060*h)
    if key in ("sachiko","shizue","natsuko","shogen"):
        actual_head|=(original[:,1]/h>high-.033)&(original[:,2]<j["neck"][2]-.027*h)
    skin=np.isin(tags,["original","core","join"])&~actual_head
    if key in ("yosai","akuro"):
        # Preserve the monks' authored shoulder, arm and chest tattoos, not the failed shin projections.
        skin&=~((original[:,1]/h>j["forearmR"][1]/h+.003)&(original[:,1]/h<high))
    col=np.ones((len(p),3))*tint
    for tag in ("original","core"):
        use=np.unique(f[skin&(tags==tag)])
        if not len(use):continue
        rgb=sample_rgb(images[tag],u[use])
        diff=rgb-tint
        # Skin value variation follows the original art without transferring cloth, black gaps or reflections.
        lumin=np.clip(diff@np.array([.30,.58,.12]),-36,27)
        color=tint+.48*lumin[:,None]+.15*np.clip(diff-lumin[:,None],-14,14)
        # Soft warm knuckles, patella and outer elbow.
        warmth=np.exp(-((normy[use]-j["shinR"][1]/h)/.026)**2)*.7+np.exp(-((normy[use]-j["forearmR"][1]/h)/.030)**2)*(px[use]>.10)*.6
        col[use]=color+warmth[:,None]*[3,-3,-5]
    tags=tags.copy()
    tags[skin]="skin"
    colors={"skin":srgb_linear(col)}
    if key in LONG:
        hair=np.unique(f[tags=="hair"])
        if len(hair):
            # At the join, sample the actual scalp painting around the ring. Fade gradually into finer
            # longitudinal highlights. A separately tiled material made a conspicuous horizontal haircut.
            _,_,_,im=src
            scalp=np.unique(f[actual_head&(tags=="original")])
            roots=hair[u[hair,1]<.001]
            _,srcix=cKDTree(p[scalp]).query(p[roots])
            _,rootix=cKDTree(p[roots][:,[0,2]]).query(p[hair][:,[0,2]])
            rgb=sample_rgb(im,u[scalp[srcix[rootix]]])
            t=np.clip(u[hair,1],0,1); lat=u[hair,0]
            phase=lat*2*np.pi
            flow=.98+.065*np.sin(phase*8+.8*t)+.035*np.cos(phase*19-.3*t)+.035*np.sin(phase*3)
            mid=hairtint[None,:]*flow[:,None]+[1,1,2]
            fade=smooth(t,0,.26)
            color=rgb*(1-fade[:,None])+mid*fade[:,None]
            hc=np.ones_like(col);hc[hair]=color
            colors["hair"]=srgb_linear(hc)
        veil=np.unique(f[tags=="veil"])
        if len(veil):
            angle=2*np.pi*u[veil,0]; t=u[veil,1]
            v=1.05+.12*np.sin(angle*7+.7*t)+.06*np.cos(angle*20-.3*t)+.045*np.sin(angle*33)
            hc=np.ones_like(col);hc[veil]=hairtint*v[:,None]+[2,2,2]
            colors["veil"]=srgb_linear(hc)
    return tags,colors


class GLB:
    def __init__(self):
        self.blob=bytearray()
        self.j={"asset":{"version":"2.0","generator":"Showdown combat body builder"},"scene":0,"scenes":[{"nodes":[]}],
                "meshes":[],"nodes":[],"skins":[],"materials":[],"buffers":[],"bufferViews":[],"accessors":[],"textures":[],"images":[]}

    def view(self,data):
        start=len(self.blob); self.blob.extend(data); self.blob.extend(b"\0"*((-len(self.blob))%4))
        idx=len(self.j["bufferViews"])
        self.j["bufferViews"].append({"buffer":0,"byteOffset":start,"byteLength":len(data)})
        return idx

    def acc(self,a,dtype,shape,bounds=False):
        arr=np.ascontiguousarray(a,dtype=dtype)
        acc={"bufferView":self.view(arr.tobytes()),"componentType":{"<f4":5126,"<u2":5123,"<u4":5125,"u1":5121}[dtype],
             "count":len(arr),"type":shape}
        if bounds: acc.update(min=arr.min(axis=0).tolist(),max=arr.max(axis=0).tolist())
        self.j["accessors"].append(acc);return len(self.j["accessors"])-1

    def material(self,name,im):
        if im is None:
            self.j["materials"].append({"name":name,"pbrMetallicRoughness":{"metallicFactor":0,"roughnessFactor":.91}})
            return len(self.j["materials"])-1
        stream=io.BytesIO()
        im.save(stream,"JPEG",quality=96,subsampling=0,optimize=True)
        idx=len(self.j["images"])
        self.j["images"].append({"bufferView":self.view(stream.getvalue()),"mimeType":"image/jpeg","name":name})
        self.j["textures"].append({"source":idx})
        self.j["materials"].append({"name":name,"pbrMetallicRoughness":{"metallicFactor":0,"roughnessFactor":.91,"baseColorTexture":{"index":idx}}})
        return len(self.j["materials"])-1

    def write(self,path):
        self.j["buffers"]=[{"byteLength":len(self.blob)}]
        data=json.dumps(self.j,separators=(",",":")).encode()
        data+=b" "*((-len(data))%4)
        with path.open("wb") as file:
            file.write(struct.pack("<4sII",b"glTF",2,28+len(data)+len(self.blob)))
            file.write(struct.pack("<I4s",len(data),b"JSON")+data)
            file.write(struct.pack("<I4s",len(self.blob),b"BIN\0"));file.write(self.blob)


def build(key, dest):
    src=original(key);p0,u0,f0,im=src
    if key in LONG:
        parts,images,tint,hairtint=rebuild_long(key,src)
        images["join"]=Image.new("RGB",(4,4),tuple(tint.astype(int)))
        images.update(hair=None,veil=None)
    else:
        parts=[((p0,u0,f0),"original")]; images={"original":clean_crown(key,src)}
        tint=skin_tint(im,p0,u0,FIGURES[key]["height"]);hairtint=None
    p,u,f,tags=flatten(parts); h=FIGURES[key]["height"]
    is_hair=np.zeros(len(p),bool);is_hair[f[np.isin(tags,["hair","veil"])].ravel()]=True
    # Raise the inner gusset, not the outer thighs. Single-view A-pose bodies often
    # join the shorts far below the hip pivots, pulling a long membrane across a kick.
    hip=np.array(FIGURES[key]["joints"]["pelvis"])
    x=(p[:,0]-hip[0])/h;y=(p[:,1]-hip[1])/h
    center=np.abs(x)<.009
    candidates=p[center&(y<-.045)&(y>-.28)&~is_hair,1]
    if len(candidates):
        apex=np.min(candidates)
        lift=np.clip((hip[1]-.075*h)-apex,0,.048*h)
        p=p.copy()
        p[:,1]+=lift*np.exp(-((p[:,1]-apex)/(.068*h))**2-(x/.031)**2)
    w,arm=get_weights(p,f,key,is_hair)
    if not np.allclose(w.sum(axis=1),1,atol=.001): raise ValueError(f"{key}: incomplete binding")
    # Sculpt the axillary saddle toward the shoulder socket. The generated A-pose
    # often carries a low triangular membrane between the upper arm and the ribs.
    h=FIGURES[key]["height"]; shoulder=FIGURES[key]["joints"]["upperArmL"][1]
    lift=.016*h*(4*arm*(1-arm))**2*np.exp(-((p[:,1]-shoulder+.062*h)/(.054*h))**2)
    p=p.copy();p[:,1]+=lift
    p,u,f,tags,w,arm=partition_fabric(p,u,f,tags,w,arm,key)
    tags,colors=tones(key,src,p,u,f,tags,images,tint,hairtint)
    signed,wrapuv,waist,hem=wrap_field(p,arm,key)
    images.update(skin=None,wrap=fabric())
    sx,sy=np.meshgrid(np.arange(128),np.arange(128))
    canvas=224+1.6*np.cos(2*np.pi*sx/4)*np.cos(2*np.pi*sy/3.2)
    images["shorts"]=Image.fromarray(np.uint8(np.stack((canvas+5,canvas+1,canvas-5),axis=-1)))
    q,ids=unique(p)
    normal=np.zeros(q.shape); a,b,c=np.moveaxis(p[f],1,0)
    fn=np.cross(b-a,c-a)
    for i in range(3):np.add.at(normal,ids[f[:,i]],fn)
    normal/=np.maximum(np.linalg.norm(normal,axis=1,keepdims=True),1e-12)
    normal=normal[ids]
    cloth=np.maximum(signed,0)
    is_top=p[:,1]/h>waist
    fold=.00065*(.5+.5*np.cos(wrapuv[:,1]*2*np.pi))**7
    offset=smooth(cloth,0,.0025)*np.where(is_top,.001+fold,.0012)
    p=p+normal*offset[:,None]
    ix=np.argsort(-w,axis=1)[:,:4]; wt=np.take_along_axis(w,ix,axis=1)
    wt/=wt.sum(axis=1,keepdims=True)
    g=GLB();doc=g.j
    j=FIGURES[key]["joints"]
    parent={"spine":"pelvis","chest":"spine","neck":"chest","head":"neck"}
    for s in "RL":
        for chain in [("chest","upperArm"+s,"forearm"+s,"hand"+s,"grip"+s),("pelvis","thigh"+s,"shin"+s,"foot"+s)]:
            parent.update(zip(chain[1:],chain[:-1]))
    ibm=[]
    for name in BONES:
        at=np.array(j[name]);base=np.array(j[parent[name]]) if name in parent else np.zeros(3)
        node={"name":name,"translation":(at-base).tolist()}
        children=[B[n] for n,v in parent.items() if v==name]
        if children:node["children"]=children
        doc["nodes"].append(node); m=np.eye(4);m[:3,3]=-at;ibm.append(m.T.ravel())
    doc["skins"]=[{"inverseBindMatrices":g.acc(ibm,"<f4","MAT4"),"joints":list(range(len(BONES))),"skeleton":0}]
    doc["scenes"][0]["nodes"].append(0)
    for tag in images:
        sel=f[tags==tag]
        if not len(sel):continue
        mat=g.material(tag,images[tag]); used,fi=np.unique(sel,return_inverse=True)
        fi=fi.reshape(-1,3)
        uv=(wrapuv if tag in ("wrap","shorts") else u)[used].copy()
        if tag in ("wrap","shorts"):
            seam=(np.ptp(uv[fi,0],axis=1)>.5)
            seam_faces=fi[seam].copy()
            flip=uv[seam_faces,0]<.5
            fix=np.unique(seam_faces[flip]); remap=np.zeros(len(used),int)
            remap[fix]=np.arange(len(fix))+len(used)
            seam_faces[flip]=remap[seam_faces[flip]];fi[seam]=seam_faces
            uv=np.vstack((uv,uv[fix]+[1,0])); used=np.r_[used,used[fix]]
        attrs={}
        for n,data,dt,shape in (("POSITION",p[used],"<f4","VEC3"),("NORMAL",normal[used],"<f4","VEC3"),
                                ("TEXCOORD_0",uv,"<f4","VEC2"),("JOINTS_0",ix[used],"u1","VEC4"),("WEIGHTS_0",wt[used],"<f4","VEC4")):
            attrs[n]=g.acc(data,dt,shape,n=="POSITION")
        if tag in colors:attrs["COLOR_0"]=g.acc(colors[tag][used],"<f4","VEC3")
        prim={"attributes":attrs,"indices":g.acc(fi.ravel(),"<u2" if len(used)<65536 else "<u4","SCALAR"),"material":mat}
        mesh=len(doc["meshes"]); doc["meshes"].append({"name":"combat_"+tag,"primitives":[prim]})
        doc["scenes"][0]["nodes"].append(len(doc["nodes"]))
        doc["nodes"].append({"name":"combat_"+tag,"mesh":mesh,"skin":0,"extras":{"showdownBody":1,"fitSurface":tag not in ("hair","veil")}})
    pending=dest.with_name(f"{dest.name}.{os.getpid()}.building")
    try:
        g.write(pending)
        pending.replace(dest)
    finally:
        pending.unlink(missing_ok=True)
    print(key,len(f),"triangles,",round(dest.stat().st_size/1e6,2),"MB",flush=True)


if __name__=="__main__":
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("fighters",nargs="*",help="Fighter IDs (default: whole roster)")
    ap.add_argument("--out",type=Path,help="Flat review output instead of the game art directory")
    args=ap.parse_args()
    for actor in args.fighters or FIGURES:
        if actor not in FIGURES: ap.error("Unknown fighter "+actor)
        path=args.out/f"{actor}.glb" if args.out else ART/actor/"combat-body.glb"
        build(actor,path)
