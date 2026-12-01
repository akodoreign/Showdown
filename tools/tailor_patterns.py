"""Build Showdown's clothing-only, metre-space sewing patterns. No source body or outfit is modified.

Run: python tools/tailor_patterns.py [fighter ...]   (NumPy, SciPy, Pillow)
"""
import argparse
import json
import math
import struct
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import gaussian_filter1d
from import_tailored_mitsue import install as install_mitsue, is_installed

ROOT = Path(__file__).resolve().parents[1]
ART = ROOT / "art" / "True3d"
OUT = ART / "tailoring"
TAU = math.tau

# face cloth / sleeve / pleats / binding / belt; sleeve length, cuff fullness,
# trouser width (0 = fitted), ankle height, textile, secondary cut and trade name.
DESIGNS = {
    "mitsue": ("84243e 732139 372a45 b57572 65223b", .89, .30, .24, .085, "brocade", "agent", "Night courier"),
    "natsuko": ("62a2ae 508998 243f60 b9534c 243953", .79, .29, .64, .16, "twill", "scout", "Wall patrol"),
    "rensei": ("7fa9bb 85acba 263f62 caccbc 2b485b", .72, .62, .85, .075, "waves", "duelist", "Iaijutsu practice"),
    "gendo": ("285947 345d48 263e3a c6a167 885d36", .82, .64, .67, .105, "lattice", "scholar", "Investigator’s field coat"),
    "shizue": ("777147 697045 454633 c29c56 675232", .73, .37, .52, .14, "twill", "captain", "Lion command coat"),
    "haruki": ("437b94 c55f31 995d2e e1bb65 b25938", .84, .93, .69, .075, "flame", "adept", "Temple traveling robes"),
    "tamotsu": ("7a638a 77607e 55455c d0bc93 9d733b", .81, .70, .62, .115, "lattice", "rider", "Caravan riding coat"),
    "sayo": ("995462 945360 476e57 d9b68b 785046", .66, .64, .72, .115, "flowers", "herbalist", "Apothecary’s work dress"),
    "yosai": ("346983 3d7181 2b5266 c2beba 30465a", .23, .17, .60, .12, "waves", "monk", "Monastery work clothes"),
    "sachiko": ("435b69 495566 713e3e c19157 9c4937", .72, .42, .62, .16, "twill", "guard", "Wall engineer"),
    "yasurugi": ("537789 527889 a28a6c d9d1b3 434148", .72, .73, .94, .08, "waves", "master", "Crane instructor"),
    "shogen": ("673a49 613540 34525a b07d59 473c42", .72, .46, .74, .13, "lattice", "lord", "Lion campaign dress"),
    "akuro": ("426e52 375e46 324b45 c29f56 655b38", .56, .32, .62, .12, "hemp", "ascetic", "Mountain disciple"),
    "chihaya": ("cabdab b8a997 31303a 9c5857 48414a", .68, .47, .12, .07, "hemp", "runner", "Road scout"),
    "katsuo": ("94aeb2 91abb4 68868a d6c9a1 a35c52", .84, .72, .78, .09, "waves", "brother", "Mist pilgrim"),
}
SPECIAL = {
    "miko": ("ddd5c5 d7cfbe 994d48 ae665e 8c463d", .90, .95, .96, .07, "flowers"),
    "kabuki": ("514468 83566a 37354f c8a662 9c6054", .91, .94, .90, .09, "brocade"),
    "shinobi": ("34303b 302e38 342e3c 994456 703444", .94, .18, .24, .085, "hemp"),
    "maid": ("485766 435261 414f60 cfc2a9 968375", .70, .62, .63, .11, "lattice"),
    "fox": ("335b46 365e49 365344 c5934d 9b7344", .79, .72, .73, .085, "flowers"),
    "soldier": ("833449 762e42 492d40 bc8353 672c40", .84, .31, .49, .13, "twill"),
    "clerk": ("4c5274 555a77 3b435e afafbc 6c7386", .82, .66, .70, .09, "brocade"),
    "pilgrim": ("866348 795941 64503f c9aa7d 92784e", .76, .64, .67, .105, "hemp"),
}
FIELD = {
    "gendo":("545642 47523c 34453e b29f79 756042",.60,.28,.35,.15,"hemp"),
    "shizue":("6f503e 837350 4b4d38 ba9868 544434",.68,.27,.39,.13,"twill"),
    "haruki":("915538 965a39 57484d d6ae78 52616a",.64,.52,.45,.10,"flame"),
    "tamotsu":("685773 7b657c 4b4650 c4ac80 786241",.72,.41,.42,.14,"hemp"),
    "sayo":("516a56 64745a 6e4a4b b9a78b 5e5147",.54,.40,.45,.14,"flowers"),
    "yosai":("66644e 58644e 3d5360 b6ad8d 494b3f",.21,.12,.43,.16,"hemp"),
    "sachiko":("59656c 4f5c69 4a505b a07a5f 885944",.61,.26,.45,.14,"twill"),
    "yasurugi":("736b5b 746f63 445665 b7ad94 4b4643",.65,.45,.60,.10,"waves"),
    "shogen":("60474b 675458 3d4c50 a58569 564846",.69,.40,.51,.125,"twill"),
    "akuro":("555d46 556446 444b3e aa925e 5b513d",.42,.25,.38,.16,"hemp"),
    "chihaya":("454b52 626069 343643 aa7971 554449",.57,.20,.10,.079,"lattice"),
    "katsuo":("889592 8d9898 556b76 c4b899 8f5e54",.71,.47,.42,.12,"hemp"),
}
# Splits are drafted independently around the leg that drives them. Long
# ceremonial dress, a single riding flap, and a short courier jacket are not
# the same garment with different paint. (Lengths are fractions of the leg.)
OVERPANELS = {
    "natsuko":(.53,.69), "rensei":(.87,.86), "gendo":(.89,.76), "shizue":(.60,.66),
    "haruki":(.90,.73), "tamotsu":(.72,.80), "sayo":(.90,.78), "yosai":(.66,.65),
    "sachiko":(.55,.64), "yasurugi":(.87,.88), "shogen":(.64,.73), "akuro":(.61,.62),
    "chihaya":(.29,.64), "katsuo":(.94,.83), "miko":(.97,.90), "kabuki":(.85,.89),
    "fox":(.91,.73),"maid":(.78,.70),"clerk":(.89,.76),"pilgrim":(.80,.73),"soldier":(.44,.67),
}


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def write(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def body_points(path):
    raw = memoryview(path.read_bytes())
    size = struct.unpack_from("<I", raw, 12)[0]
    d = json.loads(bytes(raw[20:20+size]))
    buf = raw[28+size:]
    result = []

    def visit(i, parent):
        n = d["nodes"][i]
        m = parent @ np.array(n.get("matrix", np.eye(4).ravel())).reshape(4, 4).T
        if "mesh" in n:
            for primitive in d["meshes"][n["mesh"]]["primitives"]:
                a = d["accessors"][primitive["attributes"]["POSITION"]]
                b = d["bufferViews"][a["bufferView"]]
                p = np.ndarray((a["count"], 3), "<f4", buf, b.get("byteOffset", 0)+a.get("byteOffset", 0),
                               strides=(b.get("byteStride", 12), 4))
                result.append(p @ m[:3, :3].T + m[:3, 3])
        for child in n.get("children", []):
            visit(child, m)
    for root in d["scenes"][d.get("scene", 0)]["nodes"]:
        visit(root, np.eye(4))
    return np.concatenate(result)


def texture(kind):
    # Neutral yarn, not a painted costume: colour comes from each cut piece.
    n = 256
    y, x = np.indices((n, n))
    thread = 5*np.sin(x*np.pi/2) + 4*np.sin(y*np.pi/2+.6) + 3*np.sin((x+y)*np.pi/4)
    grain = np.random.default_rng(413).normal(0, 3, (n, n))
    im = Image.fromarray(np.uint8(np.clip(224+thread+grain, 0, 255))).convert("RGB")
    p = ImageDraw.Draw(im)
    ink = (191, 188, 184)
    for j in range(-1, 5):
        for i in range(-1, 5):
            a, b = i*64+(j % 2)*32, j*64
            if kind == "waves":
                for r in (12, 19, 26, 33):
                    p.arc((a-r, b-r, a+r, b+r), 187, 353, fill=ink, width=2)
            elif kind in ("brocade", "flowers"):
                for t in range(5):
                    q = t*TAU/5
                    u, v = a+math.cos(q)*7, b+math.sin(q)*7
                    p.ellipse((u-4, v-4, u+4, v+4), outline=ink, width=2)
                if kind == "brocade":
                    p.line([(a-26,b),(a,b-26),(a+26,b),(a,b+26),(a-26,b)], fill=ink)
            elif kind == "lattice":
                p.line([(a-32,b),(a,b-22),(a+32,b),(a,b+22),(a-32,b)], fill=ink, width=2)
            elif kind == "flame":
                p.arc((a-20,b-28,a+12,b+14), 20, 190, fill=ink, width=3)
                p.arc((a-2,b-9,a+15,b+20), 210, 355, fill=ink, width=2)
            elif kind == "twill":
                for k in range(0, 64, 8):
                    p.line((a+k,b,a+k+16,b+24),fill=(209,207,204))
            else:
                p.line((a,b,a+14,b+2),fill=(200,198,193),width=2)
    return im


class Fit:
    def __init__(self, path, rig):
        self.h = rig["height"]
        self.j = {k:np.array(v)/self.h for k,v in rig["joints"].items()}
        self.p = body_points(path)/self.h
        self.cy = np.linspace(.425,.83,73)
        p, j = self.p, self.j
        # Exclude the hanging arms before measuring horizontal torso rings. Back hair
        # is deliberately outside this fitting envelope; it must fall over the cloth.
        center = j["pelvis"][0]
        self.profile = []
        arms = np.zeros(len(p),bool)
        for s in ("R","L"):
            for a,b in (("upperArm","forearm"),("forearm","hand"),("hand","grip")):
                o,end=j[a+s],j[b+s]; v=end-o
                t=((p-o)@v)/(v@v)
                arms |= (t>-.06)&(t<1.6)&(np.linalg.norm(p-o-np.clip(t,0,1.35)[:,None]*v,axis=1)<.056)
        for y in self.cy:
            pts = p[(abs(p[:,1]-y)<.009)&~arms&(abs(p[:,0]-center)<.16)]
            if len(pts)<8:
                self.profile.append(self.profile[-1] if self.profile else [.1,.065,0])
                continue
            rx=np.percentile(abs(pts[:,0]-center),97)
            core=pts[abs(pts[:,0]-center)<max(.055,rx*.74)]
            if len(core)<6: core=pts
            lo,hi=np.percentile(core[:,2],[3,98])
            self.profile.append([rx,(hi-lo)/2,(lo+hi)/2])
        self.profile=gaussian_filter1d(self.profile,1.35,axis=0)

    def torso(self,y):
        return np.array([np.interp(y,self.cy,k) for k in self.profile.T])

    def chain(self, side, arm):
        return np.array([self.j[k+side] for k in (("upperArm","forearm","hand") if arm else ("thigh","shin","foot"))])

    def radii(self,chain,ts,arm):
        p=self.p
        out=[]
        for t in ts:
            k=int(t>=.5); o, end=chain[k:k+2]; axis=end-o; axis/=np.linalg.norm(axis)
            c=np.interp(t,[0,.5,1],chain[:,0]),np.interp(t,[0,.5,1],chain[:,1]),np.interp(t,[0,.5,1],chain[:,2])
            q=p-np.array(c); along=q@axis
            near=q[abs(along)<.012]
            lateral=self.frame(axis)
            u,v=near@lateral[0],near@lateral[1]
            maxr=(.060 if arm else .10)*(1-.32*t)
            use=(u*u+v*v)<maxr**2
            if np.count_nonzero(use)>8:
                rx,rz=np.percentile(abs(u[use]),94),np.percentile(abs(v[use]),94)
            else: rx=rz=(.033 if arm else .053)*(1-.45*t)
            out.append((rx,rz))
        return gaussian_filter1d(out,1,axis=0)

    def legs(self,chain,ts,sign):
        # A hip joint is not the centre of the flesh around it. Measure the
        # *single* leg's two sides and move the trouser grain line between them.
        # A radius around the joint accidentally includes the inner opposite leg.
        points=self.p[(self.p[:,0]-self.j["pelvis"][0])*sign>=0]
        rows=[]
        for t in ts:
            c=np.array([np.interp(t,[0,.5,1],chain[:,a]) for a in range(3)])
            q=points[(abs(points[:,1]-c[1])<.007)&(abs(points[:,0]-c[0])<.094)&(abs(points[:,2]-c[2])<.104)]
            lo,hi=np.percentile(q[:,[0,2]],[1.5,98.5],axis=0)
            center=(lo+hi)*.5
            rows.append([center[0],c[1],center[1],*((hi-lo)*.5)])
        return gaussian_filter1d(rows,.85,axis=0)

    @staticmethod
    def frame(axis):
        z=np.array([0.,0.,1.]); z-=axis*(z@axis); z/=np.linalg.norm(z)
        return np.cross(z,axis),z


class Piece:
    def __init__(self,name,mat):
        self.name,self.mat=name,mat
        self.p=[];self.uv=[];self.mix=[];self.tris=[];self.life=[]

    def vertex(self,p,u,v,arm=0):
        self.p.append(p);self.uv.append((u,v));self.mix.append(arm)
        return len(self.p)-1

    def tri(self,a,b,c,life):
        self.tris.append((a,b,c)); self.life.append(life)

    def quad(self,a,b,c,d,life):
        self.tri(a,b,d,life);self.tri(b,c,d,life)


def tear(u,v,kind,seed):
    # Surface-space patches avoid the bullet-hole look: bias along warp, open
    # the hem, and enlarge the same tears rather than teleporting on impact.
    fields={
        "top": [(0.19,.47,.072,.16),(.61,.20,.087,.19),(.89,.82,.055,.10),(.45,.70,.05,.13)],
        "arm": [(0.14,.59,.16,.17),(.65,.97,.18,.24),(.89,.32,.052,.11)],
        "leg": [(0.12,.54,.11,.14),(.62,.27,.12,.12),(.39,.91,.12,.20),(.85,.76,.10,.08)],
        "skirt": [(.09,.65,.085,.22),(.40,.98,.12,.38),(.77,.87,.10,.31),(.95,.39,.045,.11)],
    }[kind]
    u=(u+seed)%1
    noise=.11*math.sin(113*u+67*v)+.095*math.sin(167*v-59*u)+.07*math.sin(239*u+109*v)
    best=9
    for x,y,w,h in fields:
        dv=(v-y)/h; du=((u-x+.5)%1-.5)/w
        best=min(best,math.hypot(du-.40*dv,dv)+noise)
    return 0 if best<.88 else 1 if best<1.85+max(0,v-.82)*2 else 2


def build(fit, actor, costume, design):
    colors,length,full,pleat,ankle,textile=design[:6]
    col=colors.split(); j=fit.j
    pieces=[]
    def piece(name,mat):
        m=Piece(name,mat); pieces.append(m);return m
    key=costume.removesuffix("_r")
    alt=costume=="field"
    seed=(sum(map(ord,actor+key))%43)/83
    if costume.endswith("_r"):
        col[1],col[3]=col[0],col[4]
        pleat*=.8; full*=.85; length=min(.98,length+.09)
    # Neck, waist and upper seat are measured in the fighter's own rig.
    shoulder=(j["upperArmL"]+j["upperArmR"])/2
    sx=(j["upperArmL"][0]-j["upperArmR"][0])/2
    waist=j["spine"][1]-.018; bottom=j["pelvis"][1]-.043
    under=shoulder[1]-.070; top=shoulder[1]+.030
    midx=j["pelvis"][0]; N=72
    shirtBottom=waist-.016 if key=="miko" else bottom
    backX=np.linspace(-sx,sx,27)
    if key=="miko":
        back=[]
        for y in fit.cy:
            stripe=fit.p[np.abs(fit.p[:,1]-y)<.009]
            row=[]
            for x in backX:
                region=stripe[np.abs(stripe[:,0]-midx-x)<.011]
                row.append(np.percentile(region[:,2],5) if len(region)>3 else np.nan)
            valid=np.isfinite(row)
            back.append(np.interp(backX,backX[valid],np.array(row)[valid]) if valid.any() else np.zeros(len(backX)))
        back=gaussian_filter1d(back,1.2,axis=0)
    low,high=24,35
    theta=np.arange(N)*TAU/N
    def shell(y,th,ease=0):
        rx,rz,zc=fit.torso(y)
        folds=.0023*math.sin(9*th+y*17)+.0017*math.sin(15*th-y*31)
        # A soft shoulder line drawn up from the armhole, not a broad horizontal cap.
        if y>under:
            rx=max(rx, np.interp(y,[under,shoulder[1]+.001,top],[sx+.008,sx+.004,sx*.58]))
        p=np.array([midx+(rx+.009+ease+folds)*math.sin(th),y,zc+(rz+.009+ease+folds)*math.cos(th)])
        if key=="miko" and math.cos(th)<-.20 and y>waist:
            zback=np.interp(p[0]-midx,backX,back[int(np.clip(np.searchsorted(fit.cy,y),0,len(back)-1))])
            p[2]-=max(0,p[2]-zback+.006)*min(1,(-math.cos(th)-.20)*3)
        return p
    shirt=piece("crossed_jacket",0);grid=[]
    for r in range(42):
        row=[]
        for i,th in enumerate(theta):
            if r<=low: y=np.interp(r,[0,low],[shirtBottom,under])
            elif r<=high:y=np.interp(r,[low,high],[under,top])
            else:y=top
            p=shell(y,th)
            if key=="miko" and r<4:
                # The blouse is tucked behind, not laid over, the hakama belt.
                p[0]=midx+(p[0]-midx)*(.85+.15*r/4);p[2]=j["pelvis"][2]+(p[2]-j["pelvis"][2])*(.85+.15*r/4)
            if r>=high:
                t=(r-high)/(41-high)
                neckY=j["neck"][1]+.008-.043*max(0,math.cos(th))**3
                neck=np.array([midx+.040*math.sin(th),neckY,j["neck"][2]+.040*math.cos(th)])
                p=p*(1-t)+neck*t
                p[1]+=.008*math.sin(math.pi*t)
            if key=="miko":
                # The outer shoulder sits below the neck. The underarm is not
                # a horizontal patch extending all the way across the back.
                p[1]-=.023*abs(math.sin(th))**2*np.clip((r-low)/(high-low),0,1)*min(1,(41-r)/5)
            shoulderMix=max(0,1-abs(r-(high+low)*.5)/13)*max(0,(abs(math.sin(th))-.59)/.41)
            row.append(shirt.vertex(p,th/TAU*5,r/41*2.7, math.copysign(shoulderMix,math.sin(th))))
        grid.append(row)
    def seam(i,r):return grid[r][i%N]
    for r in range(41):
        for i in range(N):
            if low<=r<high and any(k-6<=i<k+6 for k in (18,54)): continue
            shirt.quad(seam(i,r),seam(i+1,r),seam(i+1,r+1),seam(i,r+1),tear((i+.5)/N,(r+.5)/41,"top",seed))
    if actor=="tamotsu" and not alt:
        # A folded ivory travel mantle follows the shoulders; its uneven
        # rear drape leaves the sword arm free, instead of a rigid collar disk.
        mantle=piece("folded_ivory_travel_mantle",5);previous=None
        for r,t in enumerate(np.linspace(0,1,13)):
            row=[]
            for i,th in enumerate(theta):
                last=31+4*math.cos(th)+2*math.sin(th)
                v=40*(1-t)+last*t;r0=int(v);blend=v-r0
                a,b=seam(i,r0),seam(i,r0+1)
                p=np.array(shirt.p[a])*(1-blend)+np.array(shirt.p[b])*blend
                amount=.0045+.0018*math.cos(th*9)*t
                p+=np.array([amount*math.sin(th),.003,amount*math.cos(th)])
                row.append(mantle.vertex(p,i/N*4,t,shirt.mix[a]*(1-blend)+shirt.mix[b]*blend))
            if previous:
                for i in range(N):
                    z=(i+1)%N;mantle.quad(previous[i],previous[z],row[z],row[i],1 if t<.7 else 0)
            previous=row
    if key=="miko":
        # Folded back yoke seam to the shoulder notches, and a separate,
        # slightly raised centre-back fell. Both track the adjacent jacket.
        seamcloth=piece("miko_back_felled_seams",5)
        for begin,end,fromrow,torow in ((36,24,39,low),(36,48,39,low),(36,36,39,3)):
            previous=None
            for g in np.linspace(0,1,29):
                ry=fromrow+(torow-fromrow)*g;r=int(ry);ty=ry-r;i=begin+(end-begin)*g
                row=[]
                for offset in (-.44,.44):
                    a=i+offset;k=int(math.floor(a));t=a-k
                    v1,v2=seam(k,r),seam(k+1,r)
                    v3,v4=seam(k,r+1),seam(k+1,r+1)
                    p=((1-t)*np.array(shirt.p[v1])+t*np.array(shirt.p[v2]))*(1-ty)+((1-t)*np.array(shirt.p[v3])+t*np.array(shirt.p[v4]))*ty
                    th=a*TAU/N; p+=np.array([.0026*math.sin(th),.0008,.0026*math.cos(th)])
                    row.append(seamcloth.vertex(p,a*.15,g*4,(1-t)*shirt.mix[v1]+t*shirt.mix[v2]))
                if previous:seamcloth.quad(previous[0],previous[1],row[1],row[0],tear(i/N,r/41,"top",seed))
                previous=row
        # A miko ties the sleeves up for work. Crossed tasuki take the pull
        # across the upper back; the matching gathers narrow the upper sleeve.
        cord=piece("crossed_tasuki",4)
        for sign in (-1,1):
            prev=None
            for step,t in enumerate(np.linspace(0,1,39)):
                a=math.pi+sign*(.82-1.82*t);y=(top-.008)*(1-t)+(under-.016)*t
                row=[]
                for off in (-.039,0,.039):
                    p=shell(y,a+off,.007);p[2]-=.003+(1-abs(off)/.039)*.0015+(.0012 if sign<0 else 0)
                    row.append(cord.vertex(p,off*5,t*4))
                if prev:
                    for i in range(2):cord.quad(prev[i],prev[i+1],row[i+1],row[i],2 if t>.21 else 1)
                prev=row
    # Set-in sleeves share every armhole vertex position and its weight interpolation.
    for k,s,sign in ((18,"L",1),(54,"R",-1)):
        chain=fit.chain(s,True)
        boundary=(grid[low][k-6:k+7]+[grid[r][k+6] for r in range(low+1,high+1)]
                  +list(reversed(grid[high][k-6:k+6]))+[grid[r][k-6] for r in range(high-1,low,-1)])
        pts=np.array(shirt.p)[boundary]; ctr=pts.mean(axis=0)
        arm=piece(s+"_raglan_sleeve",1); cuffs=piece(s+"_turned_cuff",3)
        prev=None;ts=np.linspace(0,length,26)
        radii=fit.radii(chain,ts,True)
        axis=chain[1]-chain[0];axis/=np.linalg.norm(axis); ex,ez=fit.frame(axis)
        radial=pts-ctr
        angles=np.unwrap(np.arctan2(radial@ez,radial@ex))
        # Boundary need not project one-to-one (the armpit sits below the deltoid);
        # regularize the circle before it reaches the elbow.
        delta=1 if np.mean(np.diff(angles))>0 else -1
        regular=angles[0]+delta*TAU*np.arange(len(pts))/len(pts)
        for r,t in enumerate(ts):
            c=np.array([np.interp(t,[0,.5,1],chain[:,a]) for a in range(3)])
            axis=chain[1]-chain[0] if t<.50 else chain[2]-chain[1];axis=axis/np.linalg.norm(axis)
            ex,ez=fit.frame(axis);f=min(1,(r/7)); f=f*f*(3-2*f)
            row=[]
            for i,(p0,th0,th1) in enumerate(zip(pts,angles,regular)):
                th=th0*(1-f)+th1*f
                rx,rz=radii[r];hang=.004+full*(.001+.031*(t/length)**1.6)
                fold=.0035*math.sin(th*7+t*16)*(.5+t)+.0018*math.cos(th*3-t*37)
                if key=="miko":
                    u=t/length
                    cinch=math.exp(-((u-.41)/.185)**2)
                    rx*=.89-.11*cinch;rz*=.88-.10*cinch
                    hang=.002+.026*np.clip((u-.55)/.45,0,1)**1.3
                    fold+=.0028*math.cos(th*11+3*u)*cinch
                p=c+ex*((rx+hang+fold)*math.cos(th))+ez*((rz+hang+fold)*math.sin(th))
                p[1]-=hang*.24
                p=p0*(1-f)+p*f
                # Extra deltoid ease on the outside of the cap.
                p[0]+=sign*.011*math.sin(math.pi*f)
                w=shirt.mix[boundary[i]]*(1-f)+sign*f
                row.append(arm.vertex(p,i/len(pts)*2,t*3,w))
            if prev:
                for i in range(len(row)):
                    z=(i+1)%len(row)
                    arm.quad(prev[i],prev[z],row[z],row[i],tear(i/len(row),r/(len(ts)-1),"arm",seed+.21*(sign+1)))
            if key=="miko" and r in (9,10,11):
                if r==9:gather=piece(s+"_tasuki_gather",4)
                band=[]
                for i,v in enumerate(row):
                    p=arm.p[v]+.0035*(ex*math.cos(regular[i])+ez*math.sin(regular[i]))
                    band.append(gather.vertex(p,i/len(row)*2,r*.18,arm.mix[v]))
                if r!=9:
                    for i in range(len(row)):
                        z=(i+1)%len(row);gather.quad(lastGather[i],lastGather[z],band[z],band[i],1)
                lastGather=band
            if r>=len(ts)-3:
                band=[]
                for i,v in enumerate(row):
                    p=np.array(arm.p[v]);p+=.0018*(ex*math.cos(regular[i])+ez*math.sin(regular[i]))
                    band.append(cuffs.vertex(p,i/len(row)*2,r*.18,arm.mix[v]))
                if r>len(ts)-3:
                    for i in range(len(row)):
                        z=(i+1)%len(row);cuffs.quad(lastBand[i],lastBand[z],band[z],band[i],tear(i/len(row),r/(len(ts)-1),"arm",seed+.21*(sign+1)))
                lastBand=band
            prev=row
    # Two woven lapels, cut on the bias and formed directly over the front chest.
    for sign in (-1,1):
        lapel=piece(("left" if sign<0 else "right")+"_lapel",3)
        prev=None
        for k,t in enumerate(np.linspace(0,.624 if sign<0 else 1,33)):
            th=(.88-1.41*t)*sign
            y0=j["neck"][1]-.013
            y1=waist+(.020 if sign<0 else -.008)
            y=y0*(1-t)+y1*t
            row=[]
            for n,off in enumerate(np.linspace(-.11,.11,4)):
                a=th+off
                p=shell(min(y,top),a,.003)
                if y>top-.024:
                    blend=np.clip((y-top+.024)/max(.001,y0-top+.024),0,1)
                    neck=np.array([midx+.043*math.sin(a),y,j["neck"][2]+.045*math.cos(a)])
                    p=p*(1-blend)+neck*blend
                p[1]=y;p[2]+=.002+.0015*math.sin(n*math.pi/3)
                row.append(lapel.vertex(p,n*.18,k*.14))
            if prev:
                for n in range(3):lapel.quad(prev[n],prev[n+1],row[n+1],row[n],2 if t>.5 else 1)
            prev=row
    # A continuous bias-cut hip yoke under the sash; the pleats start beneath it.
    for name,y0,y1,mat in (("hip_yoke",bottom-.049,waist+.008,2),("wound_obi",waist-.027,waist+.024,4)):
        m=piece(name,mat); prev=None
        for r,t in enumerate(np.linspace(0,1,10)):
            row=[]
            for i,th in enumerate(theta):
                y=y0+(y1-y0)*t
                p=shell(y,th,.004 if mat==2 else .011+.0018*math.cos(t*TAU*3+th*.7))
                row.append(m.vertex(p,i/N*5,t))
            if prev:
                for i in range(N):
                    z=(i+1)%N;m.quad(prev[i],prev[z],row[z],row[i],tear(i/N,t*.25,"top",seed) if mat==2 else 2)
            prev=row
    if key!="miko":
        for sign in (-1,1):
            ribbon=piece(("short" if sign<0 else "long")+"_obi_end",4);prev=None
            for r,t in enumerate(np.linspace(0,1,17)):
                row=[]
                for i,off in enumerate(np.linspace(-.075,.075,4)):
                    angle=.65+sign*(.09+.18*t)+off*(1-.18*t)
                    y=waist+.009-t*(.070 if sign<0 else .094)+.007*t*off/.075
                    p=shell(y,angle,.015+.004*math.sin(t*math.pi)+.0015*math.sin(i*math.pi/3))
                    row.append(ribbon.vertex(p,i*.17,t*1.5))
                if prev:
                    for i in range(3):ribbon.quad(prev[i],prev[i+1],row[i+1],row[i],1 if t>.35 else 2)
                prev=row
    # Split, independently weighting pleats: no skirt tube bridging the legs on kicks.
    overcut=OVERPANELS.get(actor if key in ("default","field") else key)
    for s,sign in (("L",1),("R",-1)):
        chain=fit.chain(s,False); ts=np.linspace(0,1,40)
        end=max(.50,min(1,(chain[0,1]-ankle)/(chain[0,1]-chain[-1,1])))
        measurements=fit.legs(chain,ts*end,sign)
        rad=measurements[:,3:]
        m=piece(s+"_pleated_leg",2);prev=None; M=52
        for r,t in enumerate(ts):
            c=measurements[r,:3].copy()
            # Start above hip crease inside the yoke; the leg panels overlap only at their rise.
            c[1]+=.014*(1-t)**5
            row=[]
            for i in range(M):
                th=i*TAU/M
                hem=pleat*.021*t**1.4
                ease=.005+pleat*.010+.003*math.sin(t*math.pi)
                fold=(.0023+pleat*.005)*(math.cos(th*8+sign*.8*t)-.4*math.cos(th*16+sign*1.6*t))
                drape=.0025*math.sin(th*3+t*14)*math.sin(t*math.pi)
                rx,rz=rad[r]
                p=c+[(rx+ease+hem+fold)*math.sin(th),drape,(rz+ease+hem+fold)*math.cos(th)]
                # The two rises converge *inside* the continuous pelvis yoke.
                # Simply lifting two full-width leg tubes makes a shelf above the hip.
                rise=max(0,1-t/.27)**1.4
                hr,hz,hc=fit.torso(c[1])
                hip=np.array([midx+sign*hr*.40+hr*.46*math.sin(th),p[1],hc+hz*.75*math.cos(th)])
                p=p*(1-rise)+hip*rise
                row.append(m.vertex(p,i/M*2.4,t*5,sign))
            if prev:
                for i in range(M):
                    z=(i+1)%M;m.quad(prev[i],prev[z],row[z],row[i],tear(i/M,t,"leg",seed+.27*(sign+1)))
            prev=row
        if overcut and not (alt and sign<0):
            drop,coverage=overcut
            if alt:drop*=.62;coverage*=.87
            flap=piece(s+"_coat_panel",0 if key in ("fox","pilgrim","clerk") or alt else 2)
            binding=piece(s+"_coat_selvedge",3)
            prev=None
            for r,t in enumerate(np.linspace(0,1,29)):
                c=np.array([np.interp(t*drop,ts,measurements[:,k]) for k in range(3)])
                c[1]+=.005*(1-t)**3
                ii=min(len(rad)-1,int(t*drop*(len(rad)-1)));rx,rz=rad[ii]
                row=[];edge=[]
                for i,u in enumerate(np.linspace(0,1,39)):
                    th=sign*(math.pi*.55+(u-.5)*TAU*coverage+.075*math.sin(t*math.pi))
                    fluting=(.0023+pleat*.006)*math.cos(th*8+sign*1.1*t)
                    ease=.012+.014*pleat+.029*pleat*t+.005*math.sin(t*math.pi)+fluting
                    p=c+[(rx+ease)*math.sin(th),(.014*math.cos(th*2)+.018*(u-.5))*t**3,(rz+ease)*math.cos(th)]
                    rise=max(0,1-t/.34)**1.35
                    hr,hz,hc=fit.torso(c[1])
                    hip=np.array([midx+sign*hr*.4+hr*.53*math.sin(th),p[1],hc+hz*.82*math.cos(th)])
                    p=p*(1-rise)+hip*rise
                    row.append(flap.vertex(p,u*3,t*4,sign))
                    if i<2 or r>=27:
                        edge.append(binding.vertex(p+np.array([.0015*math.sin(th),0,.0015*math.cos(th)]),u*2,t*3,sign))
                if prev:
                    for i in range(len(row)-1):
                        life=tear(i/len(row),t,"skirt",seed+.24*(sign+1))
                        flap.quad(prev[i],prev[i+1],row[i+1],row[i],life)
                        if i==0 or r==28:binding.quad(lastEdge[i],lastEdge[i+1],edge[i+1],edge[i],life)
                prev=row;lastEdge=edge
    for m in pieces[:]:
        if not m.name.endswith(("sleeve","leg","jacket","panel")):continue
        # Pick only edges on a hole opened by this stage (not cuff or collar
        # boundaries). Warp ends remain anchored to the surviving cut edge.
        adj={}
        for tri,life in zip(m.tris,m.life):
            for a,b in zip(tri,(tri[1],tri[2],tri[0])):
                adj.setdefault((min(a,b),max(a,b)),[]).append(life)
        for stage in (1,2):
            fiber=piece(m.name+"_fray_"+str(stage),3)
            fiber.only_stage=stage
            for (a,b),lives in adj.items():
                roll=(a*283+b*359)%13
                if len(lives)!=2 or not (min(lives)<stage<=max(lives)) or roll>2:continue
                p,q=np.asarray(m.p[a]),np.asarray(m.p[b]);root=p*.45+q*.55;delta=q-p
                w=m.mix[a]*.45+m.mix[b]*.55
                i=fiber.vertex(root-delta*.10,0,0,w)
                fiber.vertex(root+delta*.10,1,0,w)
                fiber.vertex(root+delta*.19+[0,-(.0023+roll*.0011),.0008],.5,1,w)
                fiber.tri(i,i+1,i+2,2)
    if key=="miko":col.append("a59789")
    elif actor=="tamotsu" and not alt:col.append("ccbea5")
    return pieces,col,textile


def srgb(s):
    c=np.array([int(s[i:i+2],16)/255 for i in (0,2,4)])
    return np.where(c<=.04045,c/12.92,((c+.055)/1.055)**2.4).tolist()


def export(path, pieces,colors,textile,fit):
    d={"asset":{"version":"2.0","generator":"Showdown pattern workshop"},"scene":0,"scenes":[{"nodes":[]}],
       "nodes":[],"meshes":[],"buffers":[{}],"bufferViews":[],"accessors":[],
       "images":[{"uri":kind+".png"} for kind in (textile,"twill")],
       "textures":[{"source":i,"sampler":0} for i in (0,1)],
       "samplers":[{"magFilter":9729,"minFilter":9987,"wrapS":10497,"wrapT":10497}],
       "materials":[{"name":n,"doubleSided":True,"pbrMetallicRoughness":{"baseColorFactor":srgb(c)+[1],
            "baseColorTexture":{"index":0 if i<2 else 1},"metallicFactor":0,"roughnessFactor":[.78,.78,.91,.55,.73,.84][i]}}
            for i,(n,c) in enumerate(zip(("Face cloth","Sleeve cloth","Pleated weave","Bound silk","Obi brocade","Layered linen"),colors))]}
    buf=bytearray()
    def acc(a,kind,component,target,bounds=False):
        buf.extend(b"\0"*((-len(buf))%4)); raw=np.ascontiguousarray(a).tobytes()
        d["bufferViews"].append({"buffer":0,"byteOffset":len(buf),"byteLength":len(raw),"target":target})
        buf.extend(raw);info={"bufferView":len(d["bufferViews"])-1,"componentType":component,"type":kind,"count":len(a)}
        if bounds:info.update(min=a.min(axis=0).tolist(),max=a.max(axis=0).tolist())
        d["accessors"].append(info);return len(d["accessors"])-1
    for m in pieces:
        if not m.tris:continue
        p=np.array(m.p,dtype="<f4")*fit.h;ix=np.array(m.tris,dtype="<u2");life=np.array(m.life)
        # Face by face, orient each surface away from the torso/limb. Right and
        # left sleeves wind oppositely. Never rely on doubleSide to shade inward normals.
        tri=p[ix];norm=np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0])
        if m.name[0] in ("L","R"):
            chain=fit.chain(m.name[0],("sleeve" in m.name or "cuff" in m.name or "gather" in m.name))*fit.h
            center=tri.mean(axis=1);anchor=np.array([np.interp(center[:,1],chain[::-1,1],chain[::-1,k]) for k in range(3)]).T
        else:
            center=tri.mean(axis=1); anchor=center.copy();anchor[:,0]=fit.j["pelvis"][0]*fit.h;anchor[:,2]=0
        flip=np.sum(norm*(center-anchor),axis=1)<0
        ix[flip]=ix[flip][:,[0,2,1]];norm[flip]*=-1
        normal=np.zeros_like(p)
        for k in range(3):np.add.at(normal,ix[:,k],norm)
        normal/=np.maximum(np.linalg.norm(normal,axis=1)[:,None],1e-14)
        cut=[int(np.count_nonzero(life>=k)*3) for k in range(3)]
        if hasattr(m,"only_stage"):cut=[len(ix)*3 if k==m.only_stage else 0 for k in range(3)]
        ix=ix[np.argsort(-life,kind="stable")].ravel()
        attrs={"POSITION":acc(p,"VEC3",5126,34962,True),"NORMAL":acc(normal,"VEC3",5126,34962),
               "TEXCOORD_0":acc(np.array(m.uv,"<f4"),"VEC2",5126,34962),
               "_SEW":acc(np.array(m.mix,"<f4"),"SCALAR",5126,34962)}
        idx=len(d["meshes"]);d["scenes"][0]["nodes"].append(idx)
        d["nodes"].append({"name":m.name,"mesh":idx,"extras":{"stageCounts":cut}})
        d["meshes"].append({"primitives":[{"attributes":attrs,"indices":acc(ix,"SCALAR",5123,34963),"material":m.mat}]})
    buf.extend(b"\0"*((-len(buf))%4));d["buffers"][0]["byteLength"]=len(buf)
    doc=json.dumps(d,separators=(",",":")).encode();doc+=b" "*((-len(doc))%4)
    path.write_bytes(struct.pack("<4sIIII",b"glTF",2,28+len(buf)+len(doc),len(doc),0x4e4f534a)+doc+
                     struct.pack("<II",len(buf),0x004e4942)+buf)


def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument("fighters",nargs="*")
    ap.add_argument("--mitsue-source",type=Path,help="Original mitsue-tailored-v41 folder (read-only)")
    args=ap.parse_args()
    rigs=read(ROOT/"js"/"showdown-rig.json")["figures"]; specials=read(ART/"special-outfits-roster.json")["costumes"]
    OUT.mkdir(exist_ok=True)
    for kind in {"hemp","twill","waves","lattice","flowers","brocade","flame"}:texture(kind).save(OUT/(kind+".png"),optimize=True)
    catalog=[]
    for actor,design in DESIGNS.items():
        existing=[s["costume"] for s in specials if s["actor"]==actor]
        options=["default",*existing]+([] if existing else ["field"])
        fit=None
        if not args.fighters or actor in args.fighters:
            fit=Fit(ART/actor/(actor+"_base.glb"),rigs[actor])
        for costume in options:
            fn=f"{actor}-{costume}.glb"
            row={"actor":actor,"costume":costume,"pattern":"tailoring/"+fn}
            if costume=="field":row["name"]=design[-1]
            catalog.append(row)
            if fit:
                if (actor,costume)==("mitsue","default"):
                    if args.mitsue_source:install_mitsue(args.mitsue_source,OUT/fn)
                    elif not is_installed(OUT/fn):ap.error("--mitsue-source required to restore the authored Mitsue default")
                    continue
                style=FIELD[actor] if costume=="field" else SPECIAL.get(costume.removesuffix("_r"),design)
                pieces,col,tex=build(fit,actor,costume,style)
                export(OUT/fn,pieces,col,tex,fit)
        if fit:print(actor, len(options), "patterns",flush=True)
    write(OUT/"catalog.json",catalog)


if __name__=="__main__":
    main()
