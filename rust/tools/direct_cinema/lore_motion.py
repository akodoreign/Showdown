"""Direct, CPU-only flashback compositing from the original artwork.

make(showdown_root, shot) returns a seekable normalized-time -> BGR frame function.
No encoder, flattened start cards, video decoding, or generated-art dependencies.
"""
from __future__ import annotations

from hashlib import sha256
from io import BytesIO
from pathlib import Path
import json
import math
import os

import cv2 as cv
import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter, ImageOps

W, H = 1280, 704
SIZE = W, H
ART = Path('art/wan/flashbacks')
TRAVELER = Path('.copilot/repos/copilot-worktrees/Traveler/akodoreign-laughing-chainsaw')
IRON = {
    '01_robe.png': '9901db5241fb94b2ca36fcbf12879eaea7d177b483a2cc1b74543ca65f4c6054',
    '02_shadow.png': '67eb6c1346bebd21a5c51bff38dcf3aeef55388bd01a4acb3690b4d5b62f7901',
    '03_iron.png': '67b7d5fe1b6ede14ec23aebf9b4dd7c2fd91f9fa6b5d36233bf27c0b70e772be',
    '04_seam.png': '72a6a3953600ceb6e468cb2f427312db999dec470e246d5caf07452a95384609',
}
Y, X = np.ogrid[:H, :W]
VIGNETTE = np.clip(1 - .22 * (((X - 639.5) / 720)**2 + ((Y - 336) / 465)**2), .68, 1).astype(np.float32)


def ease(t, start=0., end=1.):
    x = max(0., min(1., (t - start) / (end - start)))
    return x*x*(3 - 2*x)


def read_image(path, digest):
    data = path.read_bytes()
    if sha256(data).hexdigest() != digest:
        raise ValueError(f'Flashback source digest mismatch: {path}')
    with Image.open(BytesIO(data)) as image:
        return image.convert('RGBA')


from publication import source_path

class Artwork:
    def __init__(self, root):
        self.root = root
        self.pins = json.loads(source_path(root, 'art/wan/flashbacks/provenance.json').read_bytes())['sources']
        self.traveler = Path(os.environ.get('SHOWDOWN_TRAVELER_ROOT', Path.home() / TRAVELER))

    def image(self, key):
        ref = self.pins[key]
        base = {'showdown': self.root, 'traveler': self.traveler}[ref['root']]
        return read_image(source_path(base, ref['path']), ref['sha256'])

    def iron(self, name):
        return read_image(source_path(self.root, 'art/wan/flashbacks/iron_rework/layers/'+name), IRON[name])


def grade(im, sat=1., gain=(1., 1., 1.)):
    rgb = ImageEnhance.Color(im.convert('RGB')).enhance(sat)
    rgb = Image.merge('RGB', tuple(c.point([min(255, round(x*g)) for x in range(256)]) for c,g in zip(rgb.split(),gain)))
    rgb.putalpha(im.getchannel('A'))
    return rgb


def bgr(im):
    return cv.cvtColor(np.asarray(im.convert('RGB')), cv.COLOR_RGB2BGR)


def cut(im, points, feather=.75):
    a = Image.new('L', im.size)
    ImageDraw.Draw(a).polygon(points, fill=255)
    if feather:
        a = a.filter(ImageFilter.GaussianBlur(feather))
    out = im.copy()
    out.putalpha(ImageChops.multiply(a, im.getchannel('A')))
    return out


def premult(im):
    a = np.asarray(im.convert('RGBA')).astype(np.float32)
    a[:,:,:3] = a[:,:,2::-1] * (a[:,:,3:4] / 255.)
    return a


def finish(im, vignette=True):
    if not vignette:
        return np.ascontiguousarray(im)
    return np.rint(im * VIGNETTE[:,:,None]).astype(np.uint8)


def blend(dst, rgba, x, y):
    h,w = rgba.shape[:2]
    x0,y0,x1,y1 = max(x,0),max(y,0),min(x+w,W),min(y+h,H)
    if x0 >= x1 or y0 >= y1:
        return
    layer = rgba[y0-y:y1-y, x0-x:x1-x]
    view = dst[y0:y1,x0:x1]
    view[:] = np.rint(np.clip(layer[:,:,:3] + view * (1 - layer[:,:,3:4]/255.),0,255)).astype(np.uint8)


def overlay(dst, rgba, x, y, sx=1., sy=None, roll=0., yaw=0., opacity=1., shade=1., center=True):
    """Warp only the covered ROI; affine for layers, projective for mask yaw."""
    if opacity <= 0:
        return
    sy = sx if sy is None else sy
    h,w = rgba.shape[:2]
    c,s = math.cos(roll), math.sin(roll)
    src = np.float32([[0,0],[w,0],[w,h],[0,h]])
    def point(u,v):
        if center:
            u,v=u-w/2,v-h/2
        z=1 + math.sin(yaw)*(u/w)*.36
        u,v=u*sx*math.cos(yaw)/z,v*sy/z
        return [x+c*u-s*v,y+s*u+c*v]
    q = np.float32([point(u,v) for u,v in src])
    xx = math.floor(q[:,0].min())-2; yy = math.floor(q[:,1].min())-2
    right = math.ceil(q[:,0].max())+2; bottom = math.ceil(q[:,1].max())+2
    x0,x1,y0,y1 = max(0,xx),min(W,right),max(0,yy),min(H,bottom)
    if x0 >= x1 or y0 >= y1:
        return
    p = cv.getPerspectiveTransform(src,q - np.float32([x0,y0]))
    layer = cv.warpPerspective(rgba,p,(x1-x0,y1-y0),flags=cv.INTER_LINEAR)
    if opacity!=1:
        layer *= opacity
    if shade!=1:
        layer[:,:,:3] *= shade
    blend(dst,layer,x0,y0)


def camera(image, x=None, y=None, zoom=1.):
    ih,iw = image.shape[:2]
    z = max(W/iw,H/ih)*zoom
    x = iw*.5 if x is None else x
    y = ih*.5 if y is None else y
    l = min(max(x-W/(2*z),0),iw-W/z)
    t = min(max(y-H/(2*z),0),ih-H/z)
    m = np.array([[z,0,-l*z],[0,z,-t*z]],dtype=np.float64)
    return cv.warpAffine(image,m,SIZE,flags=cv.INTER_LINEAR,borderMode=cv.BORDER_REPLICATE)


def sealed_tomb(a):
    paint = bgr(a.image('portal'))
    lit = paint[957:1088,1264:1424].copy()
    base = cv.GaussianBlur(lit,(0,0),4).astype(np.float32)
    y,x = np.ogrid[:131,:160]
    q = np.clip((x-8)/140,0,1)[:,:,None]
    ref = base[:,2:15].mean(axis=1)[:,None,:]*(1-q) + base[:,143:156].mean(axis=1)[:,None,:]*q
    excess = (base[:,:,1]-base[:,:,2])-(ref[:,:,1]-ref[:,:,2])
    weight = np.minimum(np.clip((x-15)/14,0,1),np.clip((143-x)/14,0,1))*np.clip((y-1)/8,0,1)*np.clip((excess-3)/17,0,1)
    dark = np.clip(lit + weight[:,:,None]*(ref-base),0,255).astype(np.uint8)
    # Bloom the painted jade streak onto its immediate stone surround; do not
    # dim the door carving, lanterns or the white band all across the floor.
    spill = cv.GaussianBlur(weight.astype(np.float32),(0,0),7)
    unlit = paint.copy()
    unlit[957:1088,1264:1424] = np.rint(dark*(1-.16*spill[:,:,None])).astype(np.uint8)
    paint[957:1088,1264:1424] = np.clip(lit+spill[:,:,None]*np.float32([13,50,4]),0,255).astype(np.uint8)
    left = premult(grade(a.image('crab'),.51,(.74,.66,.65)))
    right = premult(ImageOps.mirror(grade(a.image('warden'),.51,(.74,.66,.65))))
    def frame(t):
        u = ease(t,0,.92); zoom=1+.32*u; z=H/1082*zoom
        cy = 940 - (940-3)/zoom + H/(2*z)
        im = camera(paint,1344,cy,1088/1082*zoom)
        dim = ease(t,.13,.84)
        if dim:
            other = camera(unlit,1344,cy,1088/1082*zoom)
            im = cv.addWeighted(im,1-dim,other,dim,0)
        for is_left, p in ((True,left),(False,right)):
            s=(1.93 if is_left else 2.18)*(1+.42*u)
            x=(438-488*u)-p.shape[1]*s if is_left else 702+650*u
            y=(-10-86*u) if is_left else (-14-80*u)
            overlay(im,p,x,y,s,center=False)
        return im
    return frame


def iron_heartbeat(a):
    base=a.iron('01_robe.png')
    for name in ('02_shadow.png','03_iron.png'):
        base.alpha_composite(a.iron(name))
    base=bgr(base); seam=premult(a.iron('04_seam.png'))
    # Keep a physical dead zone around the latch; light is not an exposure change.
    xx=np.arange(W,dtype=np.float32); latch=np.clip((np.maximum(688-xx,xx-708))/8,0,1)
    seam *= latch[None,:,None]
    yy,xx=np.where(seam[:,:,3]>0); x0,x1,y0,y1=xx.min(),xx.max()+1,yy.min(),yy.max()+1
    glow=seam[y0:y1,x0:x1].copy(); x=np.arange(x0,x1,dtype=np.float32)
    def frame(t):
        # The light travels across a tapered seam: its integrated crest is at
        # authored frame 47. Align that crest to the source heartbeat transient.
        from heartbeat import IMPACT_FRAME
        t += (47-IMPACT_FRAME)/96
        attack=ease(t,.366,.473); release=1-ease(t,.473,.715)
        im=base.copy()
        if attack*release>0:
            center=490+400*ease(t,.366,.56)
            spread=42+145*ease(t,.39,.54)
            crest=(.26+.74*np.exp(-((x-center)/spread)**2))*(attack*release)
            blend(im,glow*crest[None,:,None],x0,y0)
        return im
    return frame


def queue(a):
    painting=bgr(grade(a.image('corridor'),.83,(.86,.92,1.05)))
    subjects=[]
    for key, gain in [('maker',(.71,.72,.76)),('seller',(.85,.83,.87)),('citizen',(.99,1.,1.08))]:
        im=grade(a.image(key),.8,gain); p=premult(im)
        yy,xx=np.ogrid[:p.shape[0],:p.shape[1]]
        # Shadow is suspended in scene space at the face, not a full-frame wipe.
        mask_x=(np.clip((xx-58)/55,0,1)*np.clip((355-xx)/70,0,1)).astype(np.float32)
        subjects.append((p,yy,mask_x))
    def frame(t):
        travel=ease(t,.035,.93); focus=ease(t,.43,.93)
        im=camera(painting,1390-125*travel,542+8*travel,1+.14*travel)
        for n,(p0,y,mask_x) in enumerate(subjects):
            # Enter on the distant maker alone. The closer bodies cross the
            # near plane faster, without dissolving or scaling up from zero.
            entrance=(634,-206,-690)[n]; stop=(1045,933,612)[n]
            px=entrance+(stop-entrance)*travel
            scale=(.79,.96,1.21)[n]*(1+(.06,.13,.35)[n]*travel)
            py=(232,145,57)[n]-(17,35,141)[n]*travel
            local=ease(t,(.045,.34,.60)[n],(.32,.63,.90)[n]); shadow=math.sin(math.pi*local)**.8
            p=p0
            if shadow>1.e-5:
                bar=176+154*local
                band=np.exp(-((y-bar)/18)**4) * mask_x * shadow
                p=p0.copy();p[:,:,:3] *= (1-.47*band[:,:,None])
            if n!=2 and focus>0:
                p=p.copy() if p is p0 else p;p[:,:,:3] *= 1-.19*focus
            overlay(im,p,px-p.shape[1]*scale/2,py,scale,center=False)
        return finish(im)
    return frame


_MASK_OUTLINES = (
 ((238,266),(258,268),(278,277),(289,292),(298,313),(302,337),(302,371),(298,394),(289,418),(277,434),(260,445),(241,449),(222,447),(204,439),(190,421),(182,400),(177,375),(175,345),(177,316),(185,294),(197,279),(216,269)),
 ((390,252),(411,254),(429,262),(444,279),(454,303),(458,331),(459,362),(452,392),(442,417),(429,434),(411,444),(389,447),(369,443),(351,433),(340,414),(332,389),(329,362),(330,326),(337,298),(347,276),(365,259)),
 ((546,268),(569,272),(586,284),(596,303),(604,330),(608,356),(604,386),(597,409),(585,429),(568,443),(548,449),(529,447),(510,437),(497,421),(488,398),(483,371),(482,343),(488,315),(498,290),(517,275)),
)


def masks(a):
    donor=a.image('stand'); out=[]
    for i,pts in enumerate(_MASK_OUTLINES):
        im=cut(donor,pts,.8)
        if i:
            # Remove the white photo sweep seen through the darker masks' eyes.
            patch=(0,325,768,402); alpha=im.getchannel('A')
            white=donor.crop(patch).convert('L').point(lambda p: 255 if p>223 else 0)
            alpha.paste(ImageChops.subtract(alpha.crop(patch),white),patch[:2]); im.putalpha(alpha)
        out.append(grade(im.crop(im.getbbox()),.85,(.92,.91,.98)))
    return out


def chest(a):
    src=a.image('wood')
    shell=cut(src,[(70,287),(82,276),(554,203),(705,261),(709,273),(700,524),(710,535),(709,560),(657,576),(629,567),(301,654),(276,675),(203,694),(170,670),(159,647),(108,604),(100,604),(68,578),(67,553),(76,546)])
    # Unfold the actual painted wood grain about the rear hinge. Trace the stationary rim separately.
    upper=np.float32([(85,282),(552,206),(696,263),(201,346)])
    raised=np.float32([(84,276),(553,201),(556,51),(87,127)])
    warp=cv.getPerspectiveTransform(upper,raised)
    raw=cv.warpPerspective(np.asarray(src),warp,src.size,flags=cv.INTER_LINEAR)
    lid=grade(cut(Image.fromarray(raw),[tuple(q) for q in raised],.6),.56,(.66,.59,.62))
    ImageDraw.Draw(lid).line([(87,127),(556,51),(553,201)],fill=(141,94,74,255),width=5)
    shell=grade(shell,.68,(.79,.71,.72)); lid.alpha_composite(shell)
    d=ImageDraw.Draw(lid); d.polygon([(88,283),(552,207),(694,264),(202,346)],fill=(42,25,27,255)); d.polygon([(94,287),(548,215),(669,265),(201,333)],fill=(23,16,23,255));d.line([(86,283),(202,345),(698,264)],fill=(151,91,58,255),width=5)
    front=cut(lid,[(75,277),(202,343),(703,262),(731,701),(58,701)],.6)
    return premult(lid),premult(front)


def dusk_arena(a):
    # Same original as the tournament establishing shot, not its flattened
    # card. Frame below the painted night moon, retaining the gate and paving.
    src=read_image(source_path(a.root,'assets/stages/scorpion_rooftops.webp'),
                   '31c1ae9ae56c248b721058bba9d807387f866c5303b483090e5996819cb4c684')
    court=camera(bgr(grade(src,.68,(1.03,.97,.92))),1288,603,1.49)
    # Warm afterglow peaks at the roofline; let the foreground keep its cool
    # reflections and the painted lanterns keep their local contrast.
    horizon=np.exp(-((Y-127)/135)**2).astype(np.float32)[:,:,None]
    return np.clip(court+np.float32([8,7,9])+horizon*np.float32([13,24,43]),0,255).astype(np.uint8)


def masks_take_flight(a):
    art=[premult(p) for p in masks(a)]; box,front=chest(a)
    court=dusk_arena(a)
    shade=np.exp(-(((X-610)/319)**2+((Y-656)/54)**2)).astype(np.float32)
    # Delay and radius are individual, but all turn clockwise as one lift.
    # mask, shelf XY, lift delay, initial width, terminal bearing, radius, rise.
    flyers=[(1,503,554,.093,36,2.45,143,301),(2,555,555,.145,48,3.15,229,360),
            (1,607,545,.20,52,3.95,286,391),(2,671,537,.255,59,5.2,321,142),
            (0,716,526,.298,67,6.05,402,284),(0,637,552,.25,72,0,0,0)]
    def frame(t):
        lift=ease(t,.27,.875)
        im=camera(court,640-11*(1-lift),352+12*(1-lift),1+.045*(1-lift))
        im=np.rint(im*(1-.52*shade[:,:,None])).astype(np.uint8)
        bx=263-35*lift; by=302-8*lift; scale=.91
        overlay(im,box,bx,by,scale,center=False)
        order=[]
        for n,(idx,x0,y0,delay,start_width,bearing,radius,rise) in enumerate(flyers):
            u=ease(t,delay,.875 if n==5 else .81)
            if n==5:
                # Clear the rim first, swing across the other masks, then
                # grow into a frontal hold rather than clipping the top edge.
                x=x0+192*math.sin(math.pi*u)+55*u; y=y0-356*u
                w=start_width+135*u**1.35; angle=-.24*(1-u)+.32*math.sin(math.pi*u); yaw=-.74*math.sin(math.pi*u)
            else:
                phase=bearing-2.86; theta=phase+2.86*u; r=radius*u
                x=x0+r*math.cos(theta)
                y=y0-rise*u+.2*r*(math.sin(theta)-math.sin(phase))
                w=start_width+(11+5*n)*u;angle=-.18+.37*math.sin(theta+.3*n);yaw=.57*math.sin(theta*.97)
            # Position from shelf coordinates, then stage the upward camera reframe.
            x-=35*lift; y+=16*lift
            order.append((w,u,idx,x,y,angle,yaw))
        for w,u,idx,x,y,angle,yaw in sorted(order):
            sprite=art[idx];overlay(im,sprite,x,y,w/sprite.shape[1],roll=angle,yaw=yaw,shade=.81+.19*u)
        overlay(im,front,bx,by,scale,center=False)
        return finish(im)
    return frame


def arena_peels(a):
    court=dusk_arena(a)
    tomb=camera(bgr(grade(a.image('tomb'),.91,(1.16,1.,1.04))),1344,546,1.045)
    ys=np.arange(H,dtype=np.float32)
    xs=np.broadcast_to(np.arange(W,dtype=np.float32),(H,W)); yy=np.broadcast_to(ys[:,None],(H,W)).copy()
    bend=640+32*np.sin((ys-126)/92)-22*np.sin(ys/44)+9*np.sin(ys/13)
    streak=(8*np.sin(ys/8.3)+5*np.sin(ys/3.7)+3*np.cos(ys/2.1))
    flakes=[]
    for n,(x,y,r) in enumerate([(630,170,34),(660,272,38),(590,355,56),(679,414,43),(615,508,62),(654,567,45),(610,627,31),(702,331,28)]):
        src=Image.fromarray(cv.cvtColor(court[y-r:y+r,x-r:x+r],cv.COLOR_BGR2RGB)).convert('RGBA')
        shape=[(4,r+4),(r//2,r//2),(2*r-6,1),(r*1.69,r*.79),(r*.91,r*1.34),(r*.65,2*r-4)]
        flakes.append((x,y,premult(cut(src,shape,.64)),(-1 if n%2==0 else 1)))
    def frame(t):
        q=ease(t,.085,.93)
        v=np.clip((ys-(115-265*q))/((548+516*q)),0,1)
        envelope=np.maximum(0.,np.sin(np.pi*v))**.67
        # The crack begins in the lacquer, then the two remaining painted
        # wings retreat beyond even the corners; no final-frame dissolve.
        width=(8.5+550*q)*envelope+770*ease(t,.49,.90)
        lb=bend-width*(1+.14*np.sin(ys/123)+q*.087*np.sin(ys/29))-streak*envelope*(.32+q)
        rb=bend+width*(1+.12*np.sin(ys/86+.8)+q*.11*np.sin(ys/37))-streak*envelope*(.25+.6*q)
        ld=xs-lb[:,None];rd=rb[:,None]-xs
        ins=np.minimum(ld,rd)
        reveal=np.clip(.5+ins/2.8,0,1)*(envelope[:,None]>.0005)
        # The backing remains rigid. Only the lips borrow and compress court paint.
        shadow=np.exp(-np.maximum(ins,0)/(15+14*q))*np.clip(ins/3,0,1)
        under=tomb*(1-.67*shadow[:,:,None]); im=np.rint(court*(1-reveal[:,:,None])+under*reveal[:,:,None]).astype(np.uint8)
        lip=(4+23*q)*envelope*(1+.32*np.sin(ys/23))
        for edge, distance, sign in ((lb,-ld,-1),(rb,-rd,1)):
            curl=np.clip(1.03-distance/np.maximum(lip[:,None],1),0,1)*np.clip(distance+1,0,1)*np.clip(lip[:,None]/4,0,1)
            if not np.any(curl):
                continue
            map_x=(xs+sign*(curl**1.8)*lip[:,None]*2.2).astype(np.float32)
            lifted=cv.remap(court,map_x,yy,cv.INTER_LINEAR,borderMode=cv.BORDER_REFLECT_101)
            light=np.stack((.92+curl*.14,.80+curl*.15,1.12+curl*.14),axis=2)
            a0=curl[:,:,None]*.91
            im=np.rint(np.clip(im*(1-a0)+lifted*light*a0,0,255)).astype(np.uint8)
            highlight=(np.exp(-((distance-(1.6+q))/1.5)**2)*envelope[:,None]*.55)
            im=np.rint(im*(1-highlight[:,:,None])+np.float32([72,94,157])*highlight[:,:,None]).astype(np.uint8)
        for n,(x,y,sp,sgn) in enumerate(flakes):
            start=.14+.041*n; stop=min(.97,start+.47+.038*(n%3))
            u=ease(t,start,stop);a0=ease(u,0,.115)*(1-ease(u,.67,1))
            if a0:
                x0=x+sgn*(16+118*u+18*n*u);y0=y-(65+10*(n%3))*math.sin(math.pi*u)+123*u*u
                overlay(im,sp,x0+5,y0+8,.95*(.72+.42*u),roll=sgn*(.07+u*(1.55+.22*n)),yaw=.89*math.sin(math.pi*u),opacity=a0*.21,shade=.07)
                overlay(im,sp,x0,y0,.95*(.72+.42*u),roll=sgn*(.07+u*(1.55+.22*n)),yaw=.89*math.sin(math.pi*u),opacity=a0,shade=.77+.19*math.sin(math.pi*u))
        return finish(im)
    return frame


def reflect(mirror, person):
    bronze=mirror.crop((228,37,552,399)); solid=Image.new('L',bronze.size)
    ImageDraw.Draw(solid).ellipse((2,1,319,359),fill=255)
    glass=Image.new('RGBA',bronze.size,(23,28,36,255)); f=grade(person,.57,(.62,.64,.83)); f=f.resize((258,377),Image.Resampling.LANCZOS)
    glass.alpha_composite(f,(33,7)); tint=Image.blend(glass.convert('RGB'),bronze.convert('RGB'),.27).convert('RGBA')
    pane=Image.new('L',bronze.size); ImageDraw.Draw(pane).ellipse((21,19,301,340),fill=255)
    bronze.paste(tint,(0,0),pane.filter(ImageFilter.GaussianBlur(1.4)))
    bronze.putalpha(solid.filter(ImageFilter.GaussianBlur(1.1)))
    return premult(grade(bronze,.76,(.91,.89,1.)))


def hall_of_mirrors(a):
    # Use the colonnade from the inner-hall location rather than duplicating
    # the historical seal. Silver-blue stone against warm bronze reflections.
    hall=bgr(grade(a.image('corridor'),.34,(.78,.89,1.13)))
    hall=cv.add(hall,(15,7,2,0))
    mir=a.image('mirror'); faces={k:reflect(mir,a.image(k)) for k in ('court_face','night','travel')}
    fixed=[('court_face',521,306,87,-1,.38),('night',758,306,87,1,.38),('travel',406,330,140,-1,.69),('court_face',878,328,146,1,.69),('night',177,350,225,-1,1.),('travel',1108,348,225,1,1.)]
    hanging=[(2,476,394,53,-1,.45,.10),(0,814,403,57,1,.49,.27),(1,314,442,87,-1,.8,.44),(0,971,464,98,1,.94,.58)]
    objects=[premult(p) for p in masks(a)]
    def frame(t):
        advance=ease(t,0,.94)
        im=camera(hall,1344,574+38*advance,1+.27*advance)
        for key,x,y,w,s,depth in fixed:
            p=faces[key]; z=1+.34*depth*advance; x=640+(x-640)*(1+.46*depth*advance); y=335+(y-335)*z+8*depth*advance
            overlay(im,p,x,y,w/p.shape[1]*z,sy=w/p.shape[1]*z*1.10,roll=s*.1,yaw=s*.22,shade=.82+.15*depth)
        for idx,x,y,w,s,depth,delay in hanging:
            u=ease(t,delay,min(delay+.32,.96)); z=1+.35*depth*advance
            px=640+(x-640)*(1+.39*depth*advance); py=376+(y-376)*z
            yaw=s*(1.27*(1-u)-.08*math.sin(math.pi*u)); roll=s*(.17*(1-u)+.08*math.sin(math.pi*u))
            p=objects[idx]
            overlay(im,p,px,py,w/p.shape[1]*z,roll=roll,yaw=yaw,shade=.69+.29*u)
        return finish(im)
    return frame


BEATS = {'lore_sealed_tomb':sealed_tomb,'lore_iron_heartbeat':iron_heartbeat,
         'lore_faceless_queue':queue,'lore_masks_take_flight':masks_take_flight,
         'lore_arena_peels':arena_peels,'lore_hall_of_mirrors':hall_of_mirrors}


def make(root: Path, shot: dict):
    """Return frame(t), a deterministic 704x1280 contiguous uint8 BGR array."""
    name=shot.get('name')
    if name not in BEATS:
        raise ValueError(f'Unknown direct lore shot: {name!r}')
    root=Path(root)
    cuts=json.loads(source_path(root,'art/wan/flashbacks/shots.json').read_bytes())
    if [q['name'] for q in cuts].count(name)!=1 or (shot.get('width',W),shot.get('height',H))!=SIZE:
        raise ValueError(f'Invalid flashback manifest entry or dimensions: {name!r}')
    draw=BEATS[name](Artwork(root))
    def frame(t):
        t=float(t)
        if not math.isfinite(t) or not 0 <= t <= 1:
            raise ValueError('Normalized flashback frame time must be in [0, 1]')
        return draw(t)
    return frame
