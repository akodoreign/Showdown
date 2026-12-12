"""CPU base-color cleanup for unrigged Line34 front-facing, Y-up training figures.

correct(job, src, dst) creates ONE new GLB, returning dst. Uses the generated
reference.png beside src (or job['skin_reference']), NOT the older roster art.
Requires numpy, Pillow and CPU OpenCV. No Blender, generator or network calls.

Cloth is inferred from this figure's front bake and neutral training reference.
Only the reviewed Rensei reference enables automatic *unmarked skin* recovery.
For a different reference supply skin_allow_mask: a reviewed atlas-sized 8-bit
L PNG, white = skin repair allowed. skin_protect_mask (white = immutable) wins
for BOTH cloth and skin. Never assume a tattoo, beard, or birthmark is a smear.
Front face is locked unconditionally. Reject non-opaque / unsupported materials;
this is not a UV repair, pose converter, general outfit segmenter or QA waiver.
"""
from pathlib import Path
import hashlib
import io
import json
import struct

import cv2
import numpy as np
from PIL import Image
from matte import isolate
from qa_assets.glb import Asset, need
from qa_assets.cpu_preview import draw_mesh

RENSEI_REF = 'fd4706f548242b2feaacdc8646d7119c1df021f64b8a98fa53466b85bb302716'


def _mask(path, shape):
    with Image.open(path) as im:
        need(im.format == 'PNG' and im.mode == 'L' and im.size == shape[::-1],
             'mask must be an atlas-sized grayscale PNG')
        data = np.asarray(im)
        need(np.all((data == 0) | (data == 255)), 'mask must be binary (0/255)')
        return data != 0


def _navy(rgb):
    r,g,b = np.moveaxis(rgb.astype(np.int16), -1, 0)
    return (b-r >= 9) & (b-g >= 5) & (b < 161)


def _palette(raw):
    with Image.open(io.BytesIO(raw)) as im:
        rgba, report = isolate(np.asarray(im.convert('RGB')))
    need(report['accepted'], 'reference matte failed: '+str(report['flags']))
    l,t,r,b = report['bbox_xyxy_inclusive']; a = rgba[t:b+1,l:r+1]
    opaque = a[:,:,3] == 255; rgb = a[:,:,:3]; h,w = opaque.shape
    y,x = np.ogrid[:h,:w]; y=y/h; x=abs((x+.5)/w-.5)
    navy = _navy(rgb) & opaque
    colors=[]
    for region in [(y>.23)&(y<.40)&(x<.10), (y>.56)&(y<.89)]:
        sample=rgb[navy & region]
        need(len(sample) > .72*np.count_nonzero(opaque & region) and len(sample)>100,
             'reference does not show an opaque indigo top and leggings')
        colors.append(np.median(sample,axis=0))
    # Take the fighter's midtone from exposed forearms, away from antialiasing,
    # background, ink and the brightest highlight. No fixed human skin palette.
    sample=rgb[opaque & ~navy & (x>.26) & (y>.32) & (y<.48)]
    need(len(sample)>100, 'no forearm palette evidence')
    middle=np.percentile(sample[:,1],[45,75]); sample=sample[(sample[:,1]>=middle[0])&(sample[:,1]<=middle[1])]
    # Independent support for unfamiliar figures: a blue tattoo in the mesh
    # is not a sleeve unless the corresponding reference region is cloth too.
    support=cv2.GaussianBlur(navy.astype('f'),(0,0),4)/np.maximum(
        cv2.GaussianBlur(opaque.astype('f'),(0,0),4),1.e-6)
    return np.array(colors+[np.median(sample,axis=0)],dtype='f'), support


def _raster(st, w, h):
    """Kit31-style bounded UV raster; centers in glTF's top-down UV convention."""
    a,b,c = st.transpose(1,0,2); d=b-a; e=c-a
    det=d[:,0]*e[:,1]-d[:,1]*e[:,0]
    lo=np.maximum(0,np.ceil(st.min(1)-.50001).astype(int))
    hi=np.minimum([w,h],np.floor(st.max(1)-.49999).astype(int)+1)
    wh=np.maximum(hi-lo,0); counts=wh.prod(1)*(abs(det)>1.e-10)
    ends=counts.cumsum(); start=ends-counts
    for k in range(0,int(ends[-1]),196608):
        s=np.arange(k,min(k+196608,ends[-1])); i=np.searchsorted(ends,s,'right'); off=s-start[i]
        x=lo[i,0]+off%wh[i,0]; y=lo[i,1]+off//wh[i,0]; dx=x+.5-a[i,0]; dy=y+.5-a[i,1]
        u=(dx*e[i,1]-dy*e[i,0])/det[i]; v=(d[i,0]*dy-d[i,1]*dx)/det[i]
        ok=(u>=-1e-7)&(v>=-1e-7)&(u+v<=1.0000001)
        yield i[ok],x[ok],y[ok],u[ok,None],v[ok,None]


def _front(pos,tri,uv,paint,live):
    # Match each surface texel to the same model's front silhouette, not fixed
    # Natsuko UVs. Ignore neutral background when smoothing the cloth vote.
    size=704; frame=np.zeros((size*size,3),'B'); depth=np.full(size*size,-np.inf)
    p=np.column_stack(((.5+pos[:,0])*(size-2)+1,(1-pos[:,1])*(size-2)+1,pos[:,2]))
    draw_mesh(frame,depth,p,tri[live],uv,paint,size)
    seen=np.isfinite(depth).reshape(size,size); navy=_navy(frame.reshape(size,size,3))
    def blur(m): return cv2.GaussianBlur(m.astype('f'),(0,0),4.5)
    vote=blur(navy & seen)/np.maximum(blur(seen),1.e-6)
    return vote, depth.reshape(size,size)


def _atlas(packet, bounds, palette, support, auto_skin, allow, protect):
    pos,tri,uv,paint,live=packet; orig=paint[0][:,:,:3]; h,w=orig.shape[:2]; lo,hi=bounds
    H=hi[1]-lo[1]; mid=(lo+hi)*.5
    need(.22 < (hi[0]-lo[0])/H < .94 and (hi[2]-lo[2])/H < .40, 'expected upright A-pose')
    pos=(pos-np.array([mid[0],lo[1],mid[2]]))/H
    vote,front=_front(pos,tri,uv,paint,live); size=len(vote)
    geo=pos[tri]; atlas=uv[tri]*np.array([w,h]); out=orig.copy()
    # Read-only smooth normals allow fingers to retain rounded volume after
    # removing baked arm shadows. UV seams must not become lighting seams.
    _,weld=np.unique(pos,axis=0,return_inverse=True); weld=weld.reshape(-1)
    normal=np.zeros((int(weld.max())+1,3),'f'); area=np.cross(geo[:,1]-geo[:,0],geo[:,2]-geo[:,0])
    np.add.at(normal,weld[tri].ravel(),np.repeat(area,3,axis=0)); normal/=np.maximum(np.linalg.norm(normal,axis=1,keepdims=True),1e-10)
    norm=normal[weld[tri]]
    owners=np.zeros((h,w),'B'); hold=np.zeros_like(owners)
    top,leg,skin=palette
    for i,x,y,u,v in _raster(atlas,w,h):
        a,b,c=geo[i].transpose(1,0,2); q=a+(b-a)*u+(c-a)*v
        xx,yy,zz=q.T; ax=abs(xx); old=orig[y,x]; navy=_navy(old)
        sx=np.clip(np.floor((.5+xx)*(size-2)+1).astype(int),0,size-1)
        sy=np.clip(np.floor((1-yy)*(size-2)+1).astype(int),0,size-1)
        k=vote[sy,sx]; depth=front[sy,sx]-zz  # near zero on the actual front surface
        # No smoothing across sleeves, collar or feet. On an uncertain edge,
        # retain old garment material only when its own color corroborates it.
        kit=((k>.82)|((k>.33)&navy)) & (yy>.047)&(yy<.875)
        # Don't project cloth flecks painted onto individual fingers or toes.
        kit &= ~((ax>.145)&(yy<.54)&(yy>.31))
        face=(yy>.81)&((depth<.045)|(ax>.043)|~np.isfinite(depth))
        kit &= ~face
        # Only the reviewed reference establishes these unmarked extremities
        # and the continuous calf panels. Don't generalize its cuffs to others.
        fingers=(ax>.185)&(yy<.54)&(yy>.31)
        if auto_skin:
            kit |= (yy>.076)&(yy<.32)&(ax<.15)
            kit &= ~fingers
        else:
            rh,rw=support.shape
            rx=np.clip(((xx*H/(hi[0]-lo[0])+.5)*rw).astype(int),0,rw-1)
            ry=np.clip(((1-yy)*rh).astype(int),0,rh-1)
            kit &= support[ry,rx]>.90
        warm=(old[:,0].astype('i2')>old[:,2].astype('i2')+12)
        limb=((k<.18)|((k<.79)&warm))&(((yy>.31)&(yy<.71)&(ax>.118))|(yy<.085))
        if auto_skin: limb |= fingers | (yy<.043)
        # Rear-only scalp lift fades towards the ears and hairline rather than
        # outlining a rectangular patch. No change at the forehead or temples.
        scalp=(yy>.842)&(ax<.048)&(depth>.050)&np.isfinite(depth)&~navy&warm
        approved=auto_skin if allow is None else allow[y,x]
        bare=(limb|scalp)&approved&~face&~kit
        keep=~(bare|kit)
        if protect is not None:
            keep |= protect[y,x]; bare &= ~keep; kit &= ~keep
        # UV overlaps of different owners must not become paint-order dependent.
        np.bitwise_or.at(owners,(y,x),np.where(keep,4,np.where(kit,1,2)).astype('B'))
        if kit.any():
            # Keep clipped cloth shading/detail, not the warm/white contamination.
            band=np.clip((yy[kit]-.46)/.055,0,1)[:,None]; base=leg*(1-band)+top*band
            local=old[kit].astype('f'); lift=np.clip(local[:,1]-base[:,1],-18,23)
            shade=np.where(navy[kit],lift*.76,0.)
            out[y[kit],x[kit]]=np.clip(np.rint(base+shade[:,None]),0,255).astype('B')
        if bare.any():
            rgb=old[bare].astype('f'); goal=np.maximum(skin,1); g=rgb[:,1]; ratio=g/goal[1]
            # A monotone shadow lift: leave healthy midtones and fine detail;
            # recovering a dark field is not cloning skin or mirroring a tattoo.
            weight=np.clip((.94-ratio)/.40,0,1); weight=weight*weight*(3-2*weight)
            neutral=rgb.max(1)-rgb.min(1)<39
            # Rensei's front fingers contain broad neutral/blue bake transfer.
            # Outside this reviewed case, only the explicit skin mask grants scope.
            fingers=(ax[bare]>.185)&(yy[bare]<.52)&(yy[bare]>.31)
            weight=np.maximum(weight, (neutral & fingers)*np.clip(1-ratio,0,1))
            # Preserve the directional value and 18% of local pigment even in
            # the darkest recovered areas, rather than painting a flat swatch.
            target=.82*goal[None,:]*(.84+.16*np.clip(ratio,0,1.15))[:,None]+.18*rgb
            na,nb,nc=norm[i[bare]].transpose(1,0,2)
            n=na+(nb-na)*u[bare]+(nc-na)*v[bare]
            target+=(9*n[:,1]+5*abs(n[:,2])-2)[:,None]
            def smooth(v):
                v=np.clip(v,0,1); return v*v*(3-2*v)
            fade=smooth((yy[bare]-.842)/.031)*smooth((.048-ax[bare])/.016)*smooth((depth[bare]-.050)/.026)
            weight*=np.where(scalp[bare],fade,1)
            # Toe creases on the front are real drawing, not a full dark field.
            weight*=np.where(yy[bare]<.085,.48+.52*smooth(np.maximum(depth[bare],0)/.055),1)
            corrected=rgb+(target-rgb)*weight[:,None]
            out[y[bare],x[bare]]=np.clip(np.rint(corrected),0,255).astype('B')
    hold[(owners>=3)]=1
    # Lock the entire head's front-facing bilinear footprint, even subpixel UV
    # slivers not covered by center sampling. Lock collapsed UV strokes too.
    area=(atlas[:,1,0]-atlas[:,0,0])*(atlas[:,2,1]-atlas[:,0,1])-(atlas[:,1,1]-atlas[:,0,1])*(atlas[:,2,0]-atlas[:,0,0])
    cen=geo.mean(1); sx=np.clip(((.5+cen[:,0])*(size-2)+1).astype(int),0,size-1); sy=np.clip(((1-cen[:,1])*(size-2)+1).astype(int),0,size-1)
    guard=((geo[:,:,1].max(1)>.81)&((front[sy,sx]-cen[:,2]<.048)|(abs(cen[:,0])>.045)))|(abs(area)<1e-7)
    for st in atlas[guard]: cv2.fillConvexPoly(hold,np.rint((st-.5)*16).astype('i'),1,shift=4)
    if protect is not None: hold[protect]=1
    kernel=np.ones((3,3),'B'); locked=cv2.dilate(hold,kernel)!=0
    out[locked]=orig[locked]
    # Extend two texels into genuinely unused gutters only. Never cross a held
    # or competing UV owner. Copy one neighbor's RGB, not per-channel maxima.
    active=((owners==1)|(owners==2))&~locked
    for _ in range(2):
        free=(owners==0)&~locked&~active; expanded=active.copy()
        for dy,dx in [(0,-1),(0,1),(-1,0),(1,0),(-1,-1),(1,1),(-1,1),(1,-1)]:
            a=(slice(max(0,dy),min(h,h+dy)),slice(max(0,dx),min(w,w+dx)))
            b=(slice(max(0,-dy),min(h,h-dy)),slice(max(0,-dx),min(w,w-dx)))
            m=free[a]&active[b]&~expanded[a]; out[a][m]=out[b][m]; expanded[a] |= m
        active=expanded
    return out


def _pack(asset,index,rgb):
    d=asset.doc; image=d['images'][index]; idx=image['bufferView']; payload,v=asset.view(idx)
    start=v.get('byteOffset',0); end=start+len(payload)
    need(start%4==0 and all(a['bufferView']!=idx for a in d['accessors']), 'shared or unaligned image storage')
    need(all(i==index or im.get('bufferView')!=idx for i,im in enumerate(d['images'])), 'shared image view')
    png=io.BytesIO(); Image.fromarray(rgb).save(png,format='PNG',compress_level=4); data=png.getvalue()
    # Replace in place in the logical BIN, shifting other offsets by multiples of
    # four so accessor alignment and bytes (including interleaved views) survive.
    delta=len(data)-len(payload); pad=(-delta)%4; shift=delta+pad
    for i,other in enumerate(d['bufferViews']):
        if i==idx: continue
        at=other.get('byteOffset',0)
        need(at>=end or at+other['byteLength']<=start, 'image overlaps another bufferView')
        if at>=end: other['byteOffset']=at+shift
    blob=bytes(asset.bin[:start])+data+bytes(pad)+bytes(asset.bin[end:]); v['byteLength']=len(data)
    image['mimeType']='image/png'; d['buffers'][0]['byteLength']=len(blob)
    desc=json.dumps(d,ensure_ascii=False,separators=(',',':'),allow_nan=False).encode(); desc+=b' '*(-len(desc)%4); blob+=bytes(-len(blob)%4)
    return (struct.pack('<4sIII4s',b'glTF',2,28+len(desc)+len(blob),len(desc),b'JSON')+desc+
            struct.pack('<I4s',len(blob),b'BIN\0')+blob)


def correct(job, src: Path, dst: Path) -> Path:
    """Write a distinct, never-overwritten GLB. All edits target embedded albedo."""
    src,dst=Path(src),Path(dst)
    need(src.resolve()!=dst.resolve() and dst.suffix.lower()=='.glb','expected a separate .glb destination')
    if dst.exists(): raise FileExistsError(dst)
    ref=Path(job.get('skin_reference',src.with_name('reference.png'))).read_bytes()
    palette,support=_palette(ref); auto=(job.get('fighter')=='rensei' and hashlib.sha256(ref).hexdigest()==RENSEI_REF)
    asset=Asset(src.read_bytes()); d=asset.doc
    need(len(d['meshes'])==len(d['materials'])==len(d['textures'])==len(d['images'])==1,'expected a single painted training atlas')
    r=dict(triangles=0,surface_triangles=0,issues=[],primitives=[]); packets,bounds=asset.inspect(r)
    need(len(packets)==1 and r['primitives'][0]['uv']['TEXCOORD_0']['outside_unit_corners']==0,'expected one non-tiled UV primitive')
    mat=d['materials'][0]; image=d['images'][0]; maps=r['materials'][0]['maps']
    need(list(maps)==['baseColorTexture'] and 'bufferView' in image and mat.get('alphaMode','OPAQUE')=='OPAQUE', 'only isolated opaque embedded albedo is supported')
    rgba,factor,_,_=packets[0][3]; need(np.all(factor==1) and (rgba[:,:,3]==255).all(), 'transparent or factored paint is unsupported')
    def mask(key): return _mask(job[key],rgba.shape[:2]) if job.get(key) else None
    allow,protect=mask('skin_allow_mask'),mask('skin_protect_mask')
    rgb=_atlas(packets[0],bounds,palette,support,auto,allow,protect); result=_pack(asset,0,rgb)
    need(np.array_equal(Asset(result).image(0)[:,:,:3],rgb),'embedded PNG verification failed')
    # Exclusive creation is also the race guard; don't remove a competing file.
    with dst.open('xb') as stream:
        try: stream.write(result)
        except BaseException:
            stream.close(); dst.unlink(); raise
    return dst
