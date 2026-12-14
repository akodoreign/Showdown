"""One locked macro shot. Pillow + FFmpeg CLI, CPU only; no frame spool.
Run python -B build.py [--traveler PATH] or python -B build.py --review-only.
"""
from pathlib import Path
import argparse, array, hashlib, json, math, random, subprocess as sp, sys, wave
from typing import Any, cast
from PIL import Image as I, ImageChops as C, ImageDraw as D, ImageFilter as F, ImageStat, __version__ as pillow

OUT=Path(__file__).resolve().parent
LAY=OUT/'layers'; SIZE=(1280,704); N=97; FPS=24
PORTRAIT='_tools/rpgcobo-tool/project/resource/bust/mitsue/night_neutral.png'
SOURCE='ee94c2fe10567a89b8af140e80ab77ae79307192f07d92cdf9ed47f7efc38e4e'
MOV=OUT/'lore_iron_heartbeat.mp4'; AUDIO=LAY/'heartbeat.wav'
R=I.Resampling; blur=F.GaussianBlur

def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def gray(): return I.new('L',SIZE)
def noise(rng,wh): return I.frombytes('L',wh,rng.randbytes(wh[0]*wh[1]))
def disk(x): return math.exp(-min(x*x,100))
def clamp(x): return max(0,min(255,round(x)))
def smooth(t): t=max(0,min(1,t)); return t*t*(3-2*t)
def beat(n): return smooth((n-36)/9) if n<=45 else 1-smooth((n-45)/22)
def point(u,v,z): return (round(492+402*u-79*v),round(484-69*u-109*v-81*z))
def pathuv(pts,z): return [point(u,v,z) for u,v in pts]

def cloth(swatch):
    # A dyed sleeve border turns diagonally across indigo lining. Project one
    # actual painted blossom into the macro cloth, not a tiled stock pattern.
    m=swatch.getchannel('R').resize((257,257),R.BICUBIC).load()
    w,h=SIZE; g=random.Random(143); out=bytearray(w*h*3); i=0
    for y in range(h):
        for x in range(w):
            x1=x+0.30*y; y1=y+0.21*x
            bend=27*math.sin((x-340)/220)+0.00012*(x-470)**2
            hem=y1-bend-452
            # Avoid a globally sinusoidal fabric: folds splay and taper.
            f=(24*disk((y1-bend-341)/35)-18*disk((y1-bend-378)/19)
               +24*disk((y1+0.17*x-710)/44)-17*disk((y1+.17*x-650)/30)
               +14*disk((x1-610+.21*y)/58)-14*disk((x1-545+.21*y)/48))
            light=0.65+0.38*disk((x-517)/590)*disk((y-347)/325)
            weave=(1.1*math.sin(2.1*(x1+.07*f))+1.25*math.sin(1.77*(y1+.06*f))+g.uniform(-1.8,1.8))
            if hem>0:
                # Two widely spaced, differently placed repeats from her sleeve.
                pat=0
                for cx,cy in [(271,562),(1180,511),(773,799)]:
                    u=(x-cx)*.85+(y-cy)*.35; v=-(x-cx)*.26+(y-cy)*.87+.23*f
                    if -128<u<128 and -128<v<128:
                        # Feather sample limits so no crop square survives.
                        pat=max(pat, (1-m[int(u+128),int(v+128)]/255)*smooth((118-math.hypot(u,v))/33))
                k=light*(1-.64*pat); hemline=13*disk(hem/3)-13*disk((hem-10)/7)
                col=(82+.88*f+hemline,38+.48*f+.38*hemline,46+.56*f+.53*hemline)
            else:
                k=light; lip=-18*disk((hem+5)/10)+10*disk((hem+22)/9)
                col=(44+.65*f+lip,51+.75*f+lip,61+.82*f+lip)
            for c in col: out[i]=clamp(c*k+weave); i+=1
    im=I.frombytes('RGB',SIZE,bytes(out)); d=D.Draw(im)
    # Intermittent running stitch in flat silk: contextual scale cue, not a ruler.
    for x in range(-13,w,26):
        def edge(xx): return 452-.21*xx+27*math.sin((xx-340)/220)+.00012*(xx-470)**2+9
        y=edge(x); pts=[(x,y),(x+5,edge(x+5)-.4),(x+10,edge(x+10))]
        d.line(pts,(45,25,33),width=3);d.line(pts,(111,74,74),width=1)
    return im

def iron():
    rng=random.Random(7261); obj=I.new('RGBA',SIZE); a=gray(); pen=D.Draw(a)
    # Plan-view rounding is deliberately modest. Each side is a continuous
    # forged wall; smooth bevels join the lid to the rolled edge.
    outline=[]
    for u,v,deg in [(.035,.10,180),(.965,.10,270),(.965,.90,0),(.035,.90,90)]:
        for step in range(9):
            angle=math.radians(deg+90*step/8); outline.append((u+.035*math.cos(angle),v+.10*math.sin(angle)))
    def ring(z,inset=0):return [point(inset+u*(1-2*inset),2.5*inset+v*(1-5*inset),z) for u,v in outline]
    d=D.Draw(obj); levels=[(.00,.010,0),(.035,.001,12),(.650,0,2),(.672,0,8),(.691,.006,-15),(.706,0,-9),(.740,-.002,12),(.944,-.002,8),(.983,.002,23),(1,.010,30)]
    # Bands painted with projected normal and vertical roll, dark seam integral.
    for (za,ia,_),(zb,ib,shade) in zip(levels,levels[1:]):
        lo,hi=ring(za,ia),ring(zb,ib)
        for j,(u,v) in enumerate(outline):
            jj=(j+1)%len(outline); u2,v2=outline[jj]; dx=(u2-u)*402;dy=(v2-v)*147
            norm=math.hypot(dx,dy) or 1; ny=-dx/norm; nx=dy/norm
            if nx*.4+ny>.05: continue
            value=42+(-nx*.75-ny*.40)*32+shade; color=(clamp(value-7),clamp(value),clamp(value+4),255)
            q=[lo[j],lo[jj],hi[jj],hi[j]];d.polygon(q,fill=color);pen.polygon(q,fill=255)
    lid=ring(1,.010); d.polygon(lid,fill=(102,111,116,255));pen.polygon(lid,fill=255)
    # Forge variation: coarse oxide islands + fine pitting; light travels in a
    # broad diagonal across the top rather than outlining a featureless block.
    short=noise(rng,(69,38)).resize(SIZE,R.BICUBIC); med=noise(rng,(199,108)).resize(SIZE,R.BICUBIC); micro=noise(rng,SIZE)
    pix=cast(Any,obj.load()); ap=a.load(); spx=short.load();mp=med.load();np=micro.load(); lm=gray();D.Draw(lm).polygon(lid,255);lp=lm.load()
    for y in range(200,492):
        for x in range(385,904):
            if not ap[x,y]: continue
            r,g,b,_=pix[x,y]; coarse=(spx[x,y]-128)/128; grain=(mp[x,y]-128)*.047+(np[x,y]-128)*.035
            s=x+.86*y-838; haze=31*disk(s/89)+26*disk((s+27)/31)-32*disk((x+.56*y-1023)/165)+8*disk((x-.36*y-465)/27)
            brush=1.8*math.sin((y+.175*x)*2.9+.6*coarse)
            val=.56*grain+3.2*coarse+haze*(1 if lp[x,y] else .49)+brush;warm=max(0,-coarse-.52)*4
            pix[x,y]=(clamp(r+val+warm),clamp(g+val),clamp(b+val-warm),255)
    for j in range(112):
        u,v=rng.uniform(.08,.91),rng.uniform(.09,.88); x,y=point(u,v,1);r,g,b,_=pix[x,y];o=rng.choice([-15,-12,7,9]);n=rng.choice([1,1,2,3,6,10]);d.line((x,y,x+n,y-rng.choice([0,1,2])),fill=(clamp(r+o),clamp(g+o),clamp(b+o),255))
    # A burnished front bevel catches raking light; do not draw a white outline.
    for j in range(350):
        u=.042+.913*j/350;u1=u+.913/350; q=.34+.62*disk((u-.27)/.30); c=round(113*q+42)
        d.line([point(u,.012,.992),point(u1,.012,.992)],(c,c+5,c+6),2)
    # Low-profile tongue, no padlock, carrying handles, bindings or feet.
    tongue=[(.497,.83),(.539,.83),(.539,.49),(.528,.43),(.507,.43),(.497,.48)]
    t=[point(u,0,z) for u,z in tongue];d.polygon(t,fill=(50,55,58),outline=(32,34,35));d.line(t[:2],(143,143,135),2);d.line(t[-2:]+[t[0]],(94,98,94),1)
    x,y=point(.518,0,.54);d.line((x-3,y+1,x+3,y),(28,30,32),2)
    return obj

def make_layers(traveler):
    LAY.mkdir(exist_ok=True); sw=LAY/'robe_swatch.png'
    if traveler:
        src=traveler/PORTRAIT
        assert sha(src)==SOURCE,'Traveler portrait differs'
        with I.open(src) as im: im.crop((45,359,108,426)).convert('RGB').save(sw)
    with I.open(sw) as s: cloth(s).save(LAY/'01_robe.png')
    mask=gray();D.Draw(mask).polygon([(402,372),(804,303),(925,434),(504,509)],fill=138); mask=mask.filter(blur(18))
    core=gray();D.Draw(core).polygon([point(0,0,0),point(1,0,0),point(1,1,0),point(0,1,0)],210);mask=C.screen(mask,core.filter(blur(5)))
    shadow=I.new('RGBA',SIZE,(11,9,14,0));shadow.putalpha(mask);shadow.save(LAY/'02_shadow.png');iron().save(LAY/'03_iron.png')
    m=gray();p=D.Draw(m)
    for start,end in [(.032,.492),(.545,.966)]:
        for j in range(180):
            u=start+(end-start)*j/180;u1=start+(end-start)*(j+1)/180
            strength=(.12+.88*disk((u-.65)/.30))*smooth(min((u-start)*50,(end-u)*50))
            p.line([point(u,0,.697),point(u1,0,.697)],fill=round(246*strength),width=3)
    fog=C.screen(m.filter(blur(11)).point(lambda v:min(180,v*5)),m.filter(blur(3)).point(lambda v:min(240,v*2)))
    glow=I.new('RGBA',SIZE,(225,47,34,0));glow.putalpha(fog);hot=I.new('RGBA',SIZE,(255,125,83,0));hot.putalpha(m);glow=I.alpha_composite(glow,hot); glow.save(LAY/'04_seam.png')
    # One muffled impact; no second transient, no ticking track or voice.
    rate=48000; samples=array.array('h');g=random.Random(441);z=0
    for k in range(N*2000):
        t=k/rate-40/FPS; z=.84*z+.16*g.uniform(-1,1)
        if 0<t<.55:
            phase=2*math.pi*(50*t+2.5*(1-math.exp(-t/.060)));env=(1-math.exp(-t/.020))*math.exp(-t/.10)*smooth((.55-t)/.04)
            val=.62*env*(math.sin(phase)+.28*math.sin(2*phase)+.10*z)
        else:val=0
        samples.append(round(val*32767))
    if sys.byteorder!='little': samples.byteswap()
    with wave.open(str(AUDIO),'wb') as w:w.setparams((1,2,rate,0,'NONE','not compressed'));w.writeframes(samples.tobytes())

def render():
    base=I.open(LAY/'01_robe.png').convert('RGBA')
    for f in ['02_shadow.png','03_iron.png']: base=I.alpha_composite(base,I.open(LAY/f))
    peak=I.alpha_composite(base,I.open(LAY/'04_seam.png')).convert('RGB'); base=base.convert('RGB')
    cmd=['ffmpeg','-nostdin','-hide_banner','-loglevel','error','-y','-filter_threads','1','-threads','1','-f','rawvideo','-pix_fmt','rgb24','-s','1280x704','-framerate','24','-i','pipe:0','-i',str(AUDIO),'-map','0:v','-map','1:a','-c:v','libx264','-threads','1','-preset','veryfast','-crf','16','-pix_fmt','yuv420p','-video_track_timescale','24000','-movie_timescale','24000','-c:a','aac','-b:a','96k','-movflags','+faststart',str(MOV)]
    with sp.Popen(cmd,stdin=sp.PIPE) as proc:
        assert proc.stdin is not None
        try:
            for n in range(N): proc.stdin.write(I.blend(base,peak,beat(n)).tobytes() if beat(n) else base.tobytes())
        finally:proc.stdin.close()
        if proc.wait(): raise RuntimeError('encode failed')

def review():
    streams=json.loads(sp.check_output(['ffprobe','-v','error','-count_frames','-show_streams','-of','json',str(MOV)]))['streams'];v,a=streams
    assert (v['width'],v['height'],v['avg_frame_rate'],v['nb_read_frames'],v['duration_ts'],v['time_base'])==(1280,704,'24/1','97',97000,'1/24000');assert a['sample_rate']=='48000'
    selected=[0,39,42,45,52,60,67,96]; sheet=I.new('RGB',(988,875),(21,24,30)); d=D.Draw(sheet);d.text((16,14),'MITSUE   /   THE IRON BOX     |     DECODED FRAME REVIEW',fill='#dfd6c8',font_size=20)
    vals=[]; count=0
    with sp.Popen(['ffmpeg','-v','error','-threads','1','-i',str(MOV),'-an','-filter_threads','1','-f','rawvideo','-pix_fmt','rgb24','-threads','1','pipe:1'],stdout=sp.PIPE) as proc:
        assert proc.stdout is not None
        while True:
            raw=proc.stdout.read(1280*704*3)
            if not raw: break
            frame=I.frombytes('RGB',SIZE,raw);del raw
            # Small probe in the long, unobstructed half of the front seam.
            x,y=point(.69,0,.697); r,g,b=ImageStat.Stat(frame.crop((x-5,y-4,x+6,y+5))).mean;vals.append(round(r-g,2))
            if count in selected:
                k=selected.index(count); xx=16+(k%2)*485; yy=50+(k//2)*201
                thumb=frame.resize((322,177),R.LANCZOS);sheet.paste(thumb,(xx,yy)); detail=frame.crop((682,361,838,422));sheet.paste(detail,(xx+325,yy+56));d.text((xx+330,yy+32),'SEAM / 1:1',fill='#b9a397',font_size=12);d.text((xx,yy+178),f'F{count:02}   {count/FPS:.3f} s',fill='#d6c7ae',font_size=14)
            count+=1
        if proc.wait():raise RuntimeError('decode failed')
    assert count==N; assert 44<=vals.index(max(vals))<=46 and max(vals)-vals[0]>60
    active=[i for i,q in enumerate(vals) if q>vals[0]+15]; assert active==list(range(min(active),max(active)+1))
    sheet.save(OUT/'frame-review.jpg',quality=93,subsampling=0)
    data={'pillow':pillow,'ffmpeg':sp.check_output(['ffmpeg','-version'],text=True).splitlines()[0],'decoded_frames':count,'frame_rate':v['avg_frame_rate'],'dimensions':SIZE,'video_duration_s':v['duration'],'audio_duration_s':a['duration'],'audio_codec':a['codec_name'],'audio_rate':a['sample_rate'],'red_minus_green_seam_probe':vals,'threshold_interval':[min(active),max(active)],'peak_frame':vals.index(max(vals)),'sha256':{str(p.relative_to(OUT).as_posix()):sha(p) for p in sorted([*LAY.glob('*'),MOV,OUT/'frame-review.jpg'])}}
    (OUT/'receipt.json').write_text(json.dumps(data,indent=2)+'\n',encoding='utf-8');print(count, 'frames; peak',data['peak_frame'],'interval',data['threshold_interval'], 'sha256',sha(MOV))

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--traveler',type=Path);p.add_argument('--review-only',action='store_true');args=p.parse_args()
    if not args.review_only: make_layers(args.traveler);render()
    review()
