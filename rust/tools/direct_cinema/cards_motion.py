"""Direct, CPU-only cel animation of the 17 authored stage-life cards.

Coordinates in the rigs are *original motif coordinates*, before the placement
and facing transforms. No camera transforms or animation of painted scenery.
"""
from functools import lru_cache
from pathlib import Path
import builtins
import math
import json
import re
import types
from typing import Any
import xml.etree.ElementTree as ET

import cv2
import numpy as np
from PIL import Image

TAU = math.tau
F = np.float32
SIZE = (1280, 704)
NUM = r'[-+]?(?:\d+(?:\.\d*)?|\.\d+)'
TOK = re.compile(r'[MLQCTZ]|' + NUM)

def ease(v):
    v = np.clip(v, 0, 1)
    return v*v*(3-2*v)

def beat(t, times):
    """A hand-timed breakdown with flat tangents at poses (including holds)."""
    for (a,x),(b,y) in zip(times,times[1:]):
        if t <= b:
            u=max(0,(t-a)/(b-a)); return x+(y-x)*u*u*(3-2*u)
    return times[-1][1]

def swing(p, pin, deg):
    rad=np.deg2rad(deg); c,s=np.cos(rad),np.sin(rad); x=p[:,0]-pin[0]; y=p[:,1]-pin[1]
    return np.column_stack((pin[0]+c*x-s*y,pin[1]+s*x+c*y)).astype(F)

def affine(node):
    tr=node.get('transform',''); m=np.eye(3,dtype=F)
    for op,args in re.findall(r'(translate|scale)\(([^)]+)\)',tr):
        v=list(map(float,re.findall(NUM,args))); n=np.eye(3,dtype=F)
        if op=='translate': n[:2,2]=v
        else: n[0,0],n[1,1]=v
        m=m@n
    return m

def project(p,m): return p@m[:2,:2].T+m[:2,2]

def paths(node, record=None, match=None):
    if node.tag=='ellipse':
        x,y,rx,ry=(float(node.get(k)) for k in ('cx','cy','rx','ry'))
        a=np.arange(40)*TAU/40
        return [(np.column_stack((x+rx*np.cos(a),y+ry*np.sin(a))).astype(F),True)]
    ts=TOK.findall(node.attrib['d']); i=0; out=[]; pts=[]; here=np.zeros(2); control=None
    while i<len(ts):
        cmd=ts[i];i+=1
        if cmd=='Z':
            if pts: out.append((np.asarray(pts,F),True));here=pts[0];pts=[]
            control=None;continue
        n={'M':1,'L':1,'Q':2,'T':1,'C':3}[cmd]; v=np.array(ts[i:i+2*n],float).reshape(n,2);i+=2*n
        if cmd=='M':
            if pts:out.append((np.asarray(pts,F),False))
            pts=[v[0]];here=v[0];control=None;continue
        if cmd=='T': v=np.vstack((here if control is None else 2*here-control,v));cmd='Q'
        # Subdivide straight edges too: curved cloth and neck skin must not hinge at SVG endpoints.
        chain=np.vstack((here,v)); length=np.linalg.norm(np.diff(chain,axis=0),axis=1).sum(); steps=max(2,min(64,math.ceil(length/3)))
        if match is not None:steps=next(match)
        if record is not None:record.append(steps)
        u=np.linspace(0,1,steps+1)[1:,None]; w=1-u
        seg=w*here+u*v[0] if cmd=='L' else w*w*here+2*w*u*v[0]+u*u*v[1] if cmd=='Q' else w**3*here+3*w*w*u*v[0]+3*w*u*u*v[1]+u**3*v[2]
        pts.extend(seg);here=v[-1];control=v[0] if cmd=='Q' else None
    if pts:out.append((np.asarray(pts,F),False))
    return out

def color(s):return None if s in (None,'none') else tuple(bytes.fromhex(s[1:])[::-1])

class Ink:
    def __init__(self,node,index,m):
        self.samples=[];ps=paths(node,self.samples); self.closed=[c for _,c in ps]; self.ends=np.cumsum([len(p) for p,_ in ps])[:-1]
        self.p=project(np.concatenate([p for p,_ in ps]),m);self.index=index;self.strike=self.p
        self.fill=color(node.get('fill'));self.stroke=color(node.get('stroke'));self.width=float(node.get('stroke-width',1))*abs(m[0,0]);self.tag=node.tag

class Cel:
    def __init__(self,role,who,m,alpha=1):
        self.role=role;self.who=who;self.m=m;self.alpha=alpha;self.inks=[];self.n=0
    def add(self,node,i,m):
        if node.tag=='g':
            m=m@affine(node)
            for child in node:self.add(child,i,m)
        else:
            ink=Ink(node,i,m);self.inks.append(ink)
            if self.role=='heron' and i==1:
                # A drawn strike breakdown, one Bezier segment per original segment.
                # Slide the neck out from the shoulder rather than twisting its contour flat.
                strike=ET.Element('path',d='M-64 -55 Q-38 -67 -24 -82 Q-10 -97 11 -87 Q26 -87 39 -74 Q51 -65 64 -65 Q79 -67 80 -51 Q81 -39 72 -34 L66 -19 L65 -35 Q68 -46 68 -50 Q65 -58 52 -56 Q42 -58 31 -67 Q23 -72 12 -63 Q-13 -49 -44 -53Z')
                ink.strike=paths(strike,match=iter(ink.samples))[0][0]
        self.n=max(self.n,i+1)

@lru_cache(maxsize=4)
def recipes(directory):
    # Load the author's sibling import without modifying process-global sys.path/modules.
    d=Path(directory); motifs=types.ModuleType('motifs');exec(compile((d/'motifs.py').read_bytes(),str(d/'motifs.py'),'exec'),motifs.__dict__)
    def local_import(name,*args):return motifs if name=='motifs' else builtins.__import__(name,*args)
    ns:dict[str,Any]={'__builtins__':dict(vars(builtins),__import__=local_import)};exec(compile((d/'cards.py').read_bytes(),str(d/'cards.py'),'exec'),ns)
    build_cards=ns['cards']
    return {'card_'+r[1]:r[5] for r in build_cards()}

# Order is the painter's order, including drum skins and hull rails in front of performers.
ROLES={'banner_outer':['banner0'],'banner_inner':['banner1'],'fan_gallery':['court']*5,'pond_koi':['koi','koi','ripple'],
       'courtyard_kata':['monk']*5,'flame_tender':['priest','still'],'horizon_walkers':['dead']*4,'jade_brazier':['flame'],
       'heron_strike':['heron','ripple'],'village_washers':['washer']*3+['still'],'shoji_foxes':['fox','fox','still'],
       'parapet_sentries':['guard']*2,'lion_war_drums':['lion','still','lion','still'],'troop_roar':['troop']*5,
       'junk_at_anchor':['boat'],'deck_cheer':['boat'],'ghost_runner':['ghost']*2}

def cels(key,svg):
    out=[]; ident=np.eye(3,dtype=F); stage=np.diag([2,2,1]).astype(F)
    nodes=list(ET.fromstring('<g>'+svg+'</g>'));roles=ROLES[key];assert len(nodes)==len(roles),key
    for who,(role,node) in enumerate(zip(roles,nodes)):
        m=stage@affine(node);cel=Cel(role,who,m,float(node.get('opacity',1)));out.append(cel)
        if node.tag!='g':cel.add(node,0,ident);continue
        pirate=0
        for j,ch in enumerate(node):
            if role=='boat' and key=='deck_cheer' and ch.tag=='g':
                person=Cel('pirate',pirate,m@affine(ch));pirate+=1;out.append(person)
                for k,ink in enumerate(ch):person.add(ink,k,ident)
                cel=Cel('still',who,m);out.append(cel)
            else:cel.add(ch,j,ident)
    if key=='lion_war_drums':
        # Keep the barrels in front of the legs, but let the bachi land on the visible skins.
        layered=[]
        for player,drum in zip(out[::2],out[1::2]):
            sticks=Cel('bachi',player.who,player.m,player.alpha);sticks.n=player.n
            sticks.inks=[ink for ink in player.inks if ink.index==18]
            player.inks=[ink for ink in player.inks if ink.index!=18]
            layered.extend((player,drum,sticks))
        out=layered
    return [c for c in out if c.inks]

def pose(c,ink,t,key):
    p=ink.p.copy();x,y=ink.p.T;i=ink.index;r=c.role; who=c.who
    if r=='bachi':r='lion'
    phase=t*TAU; wave=math.sin(phase); swell=.5-.5*math.cos(phase)
    if r=='still':return p
    if r.startswith('banner'):
        if i<2:return p # horizontal rod and both knots
        h=np.clip((y-15)/138,0,1);outer=r=='banner0'; v=phase-h*(2.1 if outer else 3.6); rest=-h*(2.1 if outer else 3.6)
        fold=np.sin(v)-np.sin(rest);p[:,0]+=h**1.45*((14 if outer else 8)*fold+(9 if outer else 3)*swell)
        p[:,1]-=h**1.8*((8 if outer else 4)*swell+(2.8 if outer else 2)*fold*np.sin(x*.038));return p
    if r=='koi':
        small=who==1; h=np.clip((48-x)/138,0,1);a=phase+(1.7 if small else 0)
        p[:,1]+=h*h*(12 if small else 24)*(np.sin(a-h*2)-np.sin(a-phase-h*2));p[:,0]+=(4 if small else 14)*swell
        p[:,1]+=(2 if small else -9)*swell;return swing(p,(40,0),(-5 if small else -9)*wave)
    if r=='ripple':
        expand=swell if key=='pond_koi' else beat(t,[(0,0),(.42,0),(.72,1),(1,0)])
        p[:,0]*=1+.32*expand;p[:,1]*=1+.42*expand;return p
    if r=='flame':
        if i: h=np.clip((-y-56)/38,0,1);p[:,0]+=h*(11*wave+3.5*math.sin(2*phase));p[:,1]-=h*(4*swell+2*math.sin(2*phase))
        return p
    if r=='heron':
        if i==0:return p
        # Preserve the planted legs and folded wing. The beak and eye follow the skull rigidly.
        a=beat(t,[(0,0),(.23,-15),(.32,-17),(.43,103),(.47,102),(.57,65),(.77,9),(.9,0),(1,0)])
        if a<=0:
            h=ease((-y-70)/50)*np.maximum(ease((x+16)/31),ease((-y-96)/20));return swing(p,(9,-80),a*h)
        k=a/103
        if i==1:return p+(ink.strike-p)*k
        if i==2:return p
        head=swing(p,(37,-146),103)+[34,110];return p+(head-p)*(k*(y<-100))[:,None]
    if r=='fox':
        a=beat(t,[(0,0),(.13,0),(.4,1),(.55,.87),(.81,0),(1,0)]) if not who else beat(t,[(0,0),(.31,0),(.61,1),(.75,.78),(.96,0),(1,0)])
        p[:,0]*=1-.23*a;p[:,1]*=1-.07*a;return swing(p,(-7,-12),20*a)
    if r=='boat':
        if key=='junk_at_anchor':p=swing(p,(-10,-5),2.8*wave);p[:,1]-=3.5*swell
        return p
    if r=='ghost':
        # The leg/arm outlines share paths: skin individual lobes about hip and shoulder pins.
        legs=ease((y+48)/28);back=1-ease((x+7)/14); a=wave*(43*back-31*(1-back))*legs
        p=swing(p,(0,-44),a); arms=ease((abs(x)-10)/18)*ease((-y-48)/12)*ease((y+88)/12)
        p=swing(p,(0,-76),wave*arms*np.where(x<0,-24,24));p[:,0]+=25*swell;p[:,1]-=5*wave*wave;return p
    # Figure path slots come directly from motifs.figure. Body, facial planes,
    # tiny helmet pieces, cuffs and handheld props follow their respective joint.
    pants=r in ('monk','dead','pirate','lion'); detail=c.n-(6 if pants else 7)
    ishead=(i in (7,8) or detail<=i<detail+4 or r in ('priest','court') and i in (9,10) or r in ('washer','pirate') and i==9 or r in ('lion','troop','guard') and i in (9,10))
    upper=i>=3 and not (not pants and i==c.n-1)
    dx=dy=tilt=nod=0.;right=left=wrist=0.;start=9
    if r=='court':
        a=beat(t,[(0,0),(.08+.035*who,0),(.38+.035*who,1),(.55+.035*who,.93),(.88+.02*who,0),(1,0)])
        start=11;right=-13*a;wrist=-28*a;nod=5*a
        if i in (11,12,13):
            if i==13:p=swing(p,(13,-77),wrist)
            p=swing(p,(-9,-86),right)
    elif r=='priest':
        a=beat(t,[(0,0),(.14,-.13),(.41,1),(.59,1),(.85,.08),(1,0)]);tilt=8*a;nod=5*a;dx=3*a
        if 11<=i<=15:
            # Straighten the elbow without stretching ladle, hand or bowl.
            w=ease((x+4)/33) if i<13 else 1;p[:,0]+=8*a*w;p[:,1]-=5*a*w;p=swing(p,(8,-86),5*a)
    elif r in ('monk','dead','washer'):
        start=10 if r=='washer' else 9
        if r=='monk':
            a=beat(t,[(0,0),(.15,-.12),(.32,1),(.58,1),(.84,.08),(1,0)]);dx=9*a;dy=12*a;tilt=7*a;right=37*a;left=53*a;nod=-7*a
        elif r=='dead':
            ph=phase+.8*who;g=math.sin(ph)-math.sin(.8*who);dx=3*g;dy=2*(math.cos(2*ph)-math.cos(1.6*who));tilt=5*g;nod=-4*g;right=14*g;left=-13*g
            if i<3:p=swing(p,(0,-47),np.where(x<0,23,-20)*ease((y+48)/32)*g)
        else:
            a=beat(t,[(0,0),(.09+.03*who,0),(.29+.04*who,1),(.52+.04*who,1),(.9,0),(1,0)]);tilt=-13*a;dy=-2*a;nod=-12*a;right=-23*a;left=17*a
        if i in (start,start+3):p=swing(p,(-12,-84),left)
        if i in (start+1,start+2):p=swing(p,(9,-84),right)
    elif r in ('lion','guard','troop','pirate'):
        start=10 if r=='pirate' else 14
        if r=='lion':
            # Quarter-cycle answers, alternating hands. Hold the entire chain still on the skin.
            def hit(u):return beat(u%1,[(0,0),(.052,-.10),(.125,1),(.145,1),(.21,.18),(.25,0),(1,0)])
            u=t-(.25 if who==2 else 0);a=hit(u);b=hit(u-.5)
            tilt=8*a+15*b;dx=4*a+8*b;dy=2*(a+b);nod=7*(a+b)
            # Shoulder/wrist pairs solved after torso lean for each player's placement.
            # The right/left tip targets are (26,-55)/(22,-55) in its own drum's space.
            ra,rw,la,lw=(24.93504,75.95487,102.05020,43.13799) if who==0 else (18.72185,92.40581,97.16271,59.05467)
            right=ra*a;wrist=rw*a;left=la*b
        elif r=='guard':
            a=beat(t,[(0,0),(.14,.05),(.37,1),(.61,1),(.9,0),(1,0)]);right=-32*a;left=12*a;wrist=12*a;tilt=-2*a;nod=-5*a
        else:
            lag=.035*who;a=beat(t,[(0,0),(.08+lag,-.12),(.33+lag,1),(.49+lag,.92),(.82+lag,0),(1,0)]);right=(-41 if r=='pirate' else -31)*a;left=29*a;tilt=-3*a;nod=-10*a;dy=-4*a
        if i in (start,start+2):p=swing(p,(-12,-84),left)
        if i in (start+1,start+3):p=swing(p,(10,-84),right)
        if start+4<=i<detail:
            if r=='lion':
                # Original left/right bachi occupy different subpaths of one stroke.
                hand=x<0; pl=swing(swing(p,(-25,-123),lw*b),(-12,-84),left);pr=swing(swing(p,(37,-99),wrist),(10,-84),right);p=np.where(hand[:,None],pl,pr)
            else:p=swing(swing(p,(37,-99),wrist),(10,-84),right)
    if ishead:p=swing(p,(0,-98),nod)
    # Continuous hip weighting keeps skirt/foot hems on the floor through the weight shift.
    weight=np.ones(len(p),F) if upper else 0 if i==2 else ease((-y-6)/42)
    p=swing(p,(0,-47),tilt*weight);p[:,0]+=dx*weight;p[:,1]+=dy*weight
    return p

class Canvas:
    def __init__(self,bg):self.bg=bg;self.light=cv2.cvtColor(bg,cv2.COLOR_BGR2GRAY)
    def ink(self,dst,ink,pts,scale):
        pen=max(1,round(ink.width*scale));pad=pen+2
        x,y=np.maximum(0,np.floor(pts.min(axis=0)).astype(int)-pad);x1,y1=np.minimum(SIZE,np.ceil(pts.max(axis=0)).astype(int)+pad+1)
        if x>=x1 or y>=y1:return
        ix=np.rint((pts-[x,y])*16).astype(np.int32);contours=np.split(ix,ink.ends);h,w=y1-y,x1-x
        patch=dst[y:y1,x:x1];mask=np.zeros((h,w),np.uint8)
        if ink.fill:
            cv2.fillPoly(mask,contours,255,cv2.LINE_AA,shift=4)
            yy,xx=np.ogrid[:h,:w];grad=np.clip((xx-pad)/max(1,w-2*pad)*.45+(yy-pad)/max(1,h-2*pad)*.55,0,1)
            tone=(1.11-.23*np.minimum(grad,.48)-.6*np.maximum(grad-.48,0)).astype(F)
            # Local light modulates original ink, not the plate. No source-wide grading.
            tone*=.93+.14*self.light[y:y1,x:x1].astype(F)/255
            pigment=np.clip(tone[:,:,None]*ink.fill,0,255).astype(np.uint8);self.over(patch,pigment,mask)
        if ink.stroke:
            mask.fill(0)
            for contour,closed in zip(contours,ink.closed):cv2.polylines(mask,[contour],closed,255,pen,cv2.LINE_AA,shift=4)
            self.over(patch,np.broadcast_to(np.uint8(ink.stroke),patch.shape),mask)
    @staticmethod
    def over(dst,col,mask):
        # OpenCV blendLinear avoids Python-scale float RGB intermediates on larger cels.
        a=mask.astype(F)*(1/255);dst[:]=cv2.blendLinear(dst,np.ascontiguousarray(col),1-a,a)

from publication import source_path,shot_name
from hashlib import sha256

def card_inputs(root,name):
    placement=source_path(root,'art/wan/cards/placement.json')
    row,=[r for r in json.loads(placement.read_bytes()) if r['name']==name]
    files={k:source_path(root,row[k]) for k in ('source','plate','subject_matte')}
    for k,path in files.items():
        digest=row['matte_sha256' if k=='subject_matte' else k+'_sha256']
        if sha256(path.read_bytes()).hexdigest()!=digest:raise ValueError(f'{name}: changed {k}')
    return row,files

def make(root:Path,shot:dict):
    """Return a stateless loop sampler; `root` is the Showdown repository root."""
    root=Path(root);name=shot_name(shot['name']);key=name.removeprefix('card_')
    row,files=card_inputs(root,name)
    d=source_path(root,'art/wan/cards/cards.py').parent
    source_path(root,'art/wan/cards/motifs.py')
    celset=cels(key,recipes(str(d))[name])
    with Image.open(files['source']) as im:bg=np.array(im.convert('RGB').crop(tuple(row['source_crop_xyxy'])).resize(SIZE,Image.Resampling.LANCZOS))[:,:,::-1].copy()
    plate=cv2.imread(str(files['plate']));matte=cv2.imread(str(files['subject_matte']),0);canvas=Canvas(bg)
    if plate is None or matte is None:raise FileNotFoundError(name)
    if key=='shoji_foxes':
        paper=np.zeros(matte.shape,F);paper[198:391,110:935]=np.clip((bg[198:391,110:935,2].astype(F)-80)/96,0,1)
    if key=='ghost_runner':
        rng=np.random.default_rng(431);yy,xx=np.where(matte>65);k=rng.integers(len(xx),size=145);dust=np.column_stack((xx[k],yy[k]));drift=rng.uniform([-107,-38],[-11,13],dust.shape);radius=rng.choice([1,1,2,2,3],len(k));dust_tint=plate[dust[:,1],dust[:,0]]
        # Correlated patches flake off the actual silhouette, not the painted stone.
        grain=cv2.resize(rng.random((52,93),dtype=F),SIZE,interpolation=cv2.INTER_CUBIC)*.63+cv2.resize(rng.random((161,290),dtype=F),SIZE,interpolation=cv2.INTER_LINEAR)*.37
        grain=np.clip(grain,.02,.98)
    def render(t):
        dst=bg.copy()
        for c in celset:
            alpha=c.alpha
            if c.role=='koi':alpha*=1-(.54 if c.who==0 else .13)*(.5-.5*math.cos(TAU*t))**2
            dissolve=beat(t,[(0,0),(.38,0),(.68,.98),(.80,1),(1,1)]) if c.role=='ghost' else 0
            if dissolve>=1:continue
            if alpha<=0:continue
            layer=dst if alpha==1 else dst.copy()
            for ink in c.inks:canvas.ink(layer,ink,project(pose(c,ink,t,key),c.m),abs(c.m[0,0]))
            if dissolve:
                keep=np.clip((grain+.12-dissolve*1.12)/.12,0,1)*alpha;cv2.blendLinear(dst,layer,1-keep,keep,dst=dst)
            elif layer is not dst:cv2.addWeighted(dst,1-alpha,layer,alpha,0,dst=dst)
        if key=='shoji_foxes':dst=cv2.blendLinear(bg,dst,1-paper,paper)
        if key=='heron_strike' and .415<t<.86:
            u=(t-.415)/.445;ring=dst.copy();a=.64*math.sin(math.pi*u)**.7
            for v in (u,u-.18):
                if v>0:cv2.ellipse(ring,(471,461),(int(8+82*v),int(2+13*v)),0,18,333,(180,204,200),1,cv2.LINE_AA)
            cv2.addWeighted(dst,1-a,ring,a,0,dst=dst)
        if key=='ghost_runner' and .34<t<.96:
            u=(t-.34)/.62;part=dst.copy();xy=np.rint(dust+[44*(1-u),0]+drift*u).astype(int)
            for (x,y),rad,col in zip(xy,radius,dust_tint):cv2.circle(part,(int(x),int(y)),int(rad),tuple(map(int,col)), -1,cv2.LINE_AA)
            a=.82*math.sin(math.pi*u)**1.5;cv2.addWeighted(dst,1-a,part,a,0,dst=dst)
        return dst
    # Preserve the original plate's tiny stroke antialiasing/paint differences
    # wherever the rig is stationary. Feather that correction out as ink moves.
    base=render(0);ys,xs=np.where((matte>0)|np.any(plate!=base,axis=2));box=np.s_[ys.min():ys.max()+1,xs.min():xs.max()+1];ref=base[box];residual=plate[box].astype(np.int16)-ref
    def frame(t):
        looping=row['cue'] in ('ambient','round_index')
        t=float(t)%1 if looping else max(0.,min(float(t),1.))
        if key=='horizon_walkers' and t==0:return bg.copy()
        if t==0:return plate.copy()
        dst=render(t);p=dst[box]
        change=cv2.dilate(cv2.absdiff(p,ref).max(axis=2),np.ones((13,13),np.uint8))
        retain=1-ease((min(t,1-t) if looping else t)/.045)*np.minimum(1,change.astype(F)/18)
        p[:]=np.clip(np.rint(p+residual*retain[:,:,None]),0,255).astype(np.uint8)
        if key=='horizon_walkers':
            visibility=float(ease(t/.055)*(1-ease((t-.35)/.42)))
            return cv2.addWeighted(bg,1-visibility,dst,visibility,0)
        if key=='ghost_runner' and t>=.96:return bg.copy()
        return dst
    return frame
