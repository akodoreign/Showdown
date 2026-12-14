"""Render, decode and test the sealed Tomb insert. Python 3, Pillow, ffmpeg + ffprobe.
Run from any directory; only this script's directory is written. No frame sequence on disk.
"""
import argparse, csv, hashlib, json, math, platform, shutil, subprocess as sp
from pathlib import Path
from PIL import Image, ImageChops as C, ImageDraw, ImageEnhance, ImageFilter, ImageFont, ImageOps, ImageStat, __version__ as PIL_VERSION

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[3]
MOV = OUT/'lore_sealed_tomb.mp4'
W,H,N,FPS = 1280,704,97,24
SIZE = (W,H)
BIC = Image.Resampling.BICUBIC
DEFAULT = Path.home()/'.copilot/repos/copilot-worktrees/Traveler/akodoreign-laughing-chainsaw'
BUST = '_tools/rpgcobo-tool/project/resource/bust/'
PINS = {'portal':('art/backdrops/tomb_of_iuchiban_333.png','24d910b2aadc62dfdbbf6cad1e0cac8e3b59d6e0070908a47cb14938dc64bda7'),
        'left':(BUST+'npc_crab_bushi/neutral.png','c1475eef7b26bc7faef6f8a953f2d36dcd494a38d1cf1100cd836f019a5f0e52'),
        'right':(BUST+'npc_hida_bushi/neutral.png','2d5c2b99c92ba9bf985e0902adcf7ce8574d68fc5f03738d785fe1c00e387e88')}

def require(test, text):
    if not test: raise RuntimeError(text)

def sha(p):
    with p.open('rb') as f: return hashlib.file_digest(f,'sha256').hexdigest()

def load(trav):
    pins={}; images={}
    for key,(path,digest) in PINS.items():
        p=(ROOT if key=='portal' else trav)/path
        require(sha(p)==digest, f'Unexpected source: {p}')
        with Image.open(p) as im: images[key]=im.copy()
        pins[key]=dict(root='Showdown' if key=='portal' else 'Traveler',path=path,sha256=digest,size=images[key].size)
    return images,pins

# Only the existing green floor reflection below the bottom stair is extinguished.
# Estimate unlit floor chroma/value from adjacent pixels of the same horizontal band;
# keep the original high-frequency stone detail. Store only the small corrected patch.
LEAK=(1264,957,1424,1088)
def unlit(im):
    patch=im.crop(LEAK); smooth=patch.filter(ImageFilter.GaussianBlur(4)); px=smooth.load(); orig=patch.load(); out=patch.copy(); dst=out.load()
    for y in range(patch.height):
        samples=[[sum(px[x,y][c] for x in span)/len(span) for c in range(3)] for span in (range(2,15),range(143,156))]
        for x in range(15,143):
            q=(x-8)/140; edge=max(0,min(1,(x-15)/14,(143-x)/14,(y-1)/8)); ref=[a*(1-q)+b*q for a,b in zip(*samples)]
            # Excess relative green compared to neighbouring floor, not reflected red lights.
            excess=(px[x,y][1]-px[x,y][0])-(ref[1]-ref[0]); a=edge*max(0,min(1,(excess-3)/17))
            dst[x,y]=tuple(max(0,min(255,round(v+a*(r-s)))) for v,r,s in zip(orig[x,y],ref,px[x,y]))
    return patch,out

def ease(v):
    v=max(0,min(1,v)); return v*v*(3-2*v)

def map_at(i):
    t=ease(i/88); z=1+.32*t; scale=H/1082*z
    # Zoom about the lower centreline, putting the seal closer to centre as we enter.
    bx=1344-W/(2*scale); by=940-(940-3)/z
    return t,z,scale,bx,by,ease((i-13)/68)

def grade(im,flip):
    alpha=im.getchannel('A'); rgb=ImageEnhance.Color(im.convert('RGB')).enhance(.51)
    rgb=Image.merge('RGB',tuple(ch.point(lambda v,f=f: round(v*f)) for ch,f in zip(rgb.split(),(.74,.66,.65))))
    rgb.putalpha(alpha); return ImageOps.mirror(rgb) if flip else rgb

def project(im,scale,x,y):
    # Subpixel sampling in premultiplied alpha. Only the visible rectangle is rendered.
    box=(max(0,math.floor(x)),max(0,math.floor(y)),min(W,math.ceil(x+scale*im.width)),min(H,math.ceil(y+scale*im.height)))
    if box[0]>=box[2] or box[1]>=box[3]: return None,None
    layer=im.transform((box[2]-box[0],box[3]-box[1]),Image.Transform.AFFINE,(1/scale,0,(box[0]-x)/scale,0,1/scale,(box[1]-y)/scale),BIC).convert('RGBA')
    return box[:2],layer

def render(i,painting,fg,leak):
    t,z,k,bx,by,fade=map_at(i); roi=(bx,by,bx+W/k,by+H/k)
    require(roi[0]>=2 and roi[1]>=2 and roi[2]<=painting.width-2 and roi[3]<=painting.height-2,'Outside painting')
    bg=painting.transform(SIZE,Image.Transform.EXTENT,roi,BIC); frame=bg.copy()
    # Project the tiny patched region separately rather than copying/mutating the painting.
    if fade:
        p=Image.blend(*leak,fade); x,y=(LEAK[0]-bx)*k,(LEAK[1]-by)*k
        # Use the original painting sampler at the patch edges by excluding its unchanged border.
        l,r=max(0,math.ceil(x+2*k)),min(W,math.floor(x+(p.width-2)*k)); top=max(0,math.ceil(y+2*k))
        if top<H: frame.paste(p.transform((r-l,H-top),Image.Transform.AFFINE,(1/k,0,(l-x)/k,0,1/k,(top-y)/k),BIC),(l,top))
    stat={'frame':i,'pts_s':round(i/FPS,6),'camera_zoom':round(z,8),'paint_x0':round(bx,4),'paint_y0':round(by,4),'paint_x1':round(roi[2],4),'paint_y1':round(roi[3],4),'leak_extinguished':round(fade,8)}
    visible=Image.new('L',SIZE)
    for side,im in fg.items():
        left=side=='left'; s=(1.93 if left else 2.18)*(1+.42*t); inner=(438-488*t) if left else (702+650*t); x=inner-im.width*s if left else inner; y=(-10-86*t) if left else (-14-80*t)
        # Actual post-mirror opaque cut edges, not just layer canvas bounds.
        edge=im.crop((im.width-2 if left else 0,0,im.width if left else 2,im.height)).getchannel('a').point(lambda a:255 if a>16 else 0).getbbox()
        edge_y=y+s*edge[1]; bottom=y+s*(im.height if not left else 495) # conservative start of left lower silhouette
        require(y<=-2 and edge_y>=H+2 and bottom>=H+2,'Portrait truncation could be visible')
        require((x < -2 if left else x+im.width*s > W+2),'Outer portrait edge visible')
        pos,layer=project(im,s,x,y); stat[side+'_visible_alpha_pixels']=0
        if pos:
            a=layer.getchannel('A'); frame.paste(layer,pos,a); visible.paste(a,pos); stat[side+'_visible_alpha_pixels']=sum(a.histogram()[1:])
        stat.update({side+'_scale':round(s,7),side+'_inner_x':round(inner,3),side+'_inner_cut_y':round(edge_y,2),side+'_lower_contour_y':round(bottom,2)})
    return frame,bg,visible,stat

def mean(im,mask=None): return round(sum(ImageStat.Stat(im,mask).mean)/len(im.getbands()),4)

def thumb(board,im,x,y,w,h,label):
    board.paste(im.resize((w,h),Image.Resampling.LANCZOS),(x,y));ImageDraw.Draw(board).text((x+7,y+h+4),label,fill='#e2d9bf',font=ImageFont.load_default(size=15 if w>=640 else 12))

def encode(ff,painting,fg,leak):
    cmd=[ff,'-v','error','-y','-filter_threads','1','-f','rawvideo','-pix_fmt','rgb24','-s','1280x704','-r','24','-i','pipe:0','-an','-vf','scale=out_color_matrix=bt709:out_range=tv,format=yuv420p','-c:v','libx264','-threads','1','-preset','fast','-tune','zerolatency','-crf','15','-x264-params','bframes=0:rc-lookahead=0:sync-lookahead=0:ref=1','-colorspace','bt709','-color_primaries','bt709','-color_trc','bt709','-color_range','tv','-video_track_timescale','24000','-movie_timescale','24000','-movflags','+faststart',str(MOV)]
    with sp.Popen(cmd,stdin=sp.PIPE) as proc:
        assert proc.stdin is not None
        for i in range(N):
            frame=render(i,painting,fg,leak)[0];proc.stdin.write(frame.tobytes()); del frame
        proc.stdin.close();require(proc.wait()==0,'Encoder failed')

def registration(decoded,ref,xy):
    # Register textured landmarks to actual decoded luma, with a residual check.
    x,y=map(round,xy); refbox=(x-11,y-17,x+12,y+18); patch=ref.crop(refbox)
    def score(dx,dy): return mean(C.difference(patch,decoded.crop(tuple(v+(dx if n%2==0 else dy) for n,v in enumerate(refbox)))))
    cost,dx,dy=min((score(dx,dy),dx,dy) for dx in range(-3,4) for dy in range(-3,4)); require(cost<6, f'Unmatched landmark {xy}: {cost}');return x+dx,y+dy

def audit(ff,probe,painting,fg,leak,pins):
    data=json.loads(sp.check_output([probe,'-v','error','-threads','1','-count_frames','-show_streams','-show_format','-of','json',str(MOV)]));stream=data['streams'][0];require(len(data['streams'])==1 and (stream['width'],stream['height'],stream['avg_frame_rate'],stream['nb_read_frames'],stream['duration_ts'],stream['time_base'])==(W,H,'24/1',str(N),97000,'1/24000'),'Bad media timing or format')
    ts=json.loads(sp.check_output([probe,'-v','error','-select_streams','v','-show_packets','-show_entries','packet=pts,duration','-of','json',str(MOV)]))['packets'];require([(int(p['pts']),int(p['duration'])) for p in ts]==[(i*1000,1000) for i in range(N)],'Irregular samples')
    board=Image.new('RGB',(1316,3*386+48),'#151617');d=ImageDraw.Draw(board);d.text((12,11),'SEALED TOMB   /   SOURCE AND DECODED CUT     |     97 FRAMES   /   24 FPS',fill='#f3dba9',font=ImageFont.load_default(size=19));thumb(board,render(0,painting,fg,leak)[1],12,48,640,352,'SOURCE  /  opening camera crop, no foreground');allframes=Image.new('RGB',(1600,10*110),'#151617');rows=[]
    cmd=[ff,'-v','error','-hwaccel','none','-threads','1','-i',str(MOV),'-filter_threads','1','-threads','1','-f','rawvideo','-pix_fmt','rgb24','pipe:1']
    with sp.Popen(cmd,stdout=sp.PIPE) as proc:
        assert proc.stdout is not None
        for i in range(N):
            buf=proc.stdout.read(W*H*3);require(len(buf)==W*H*3,f'Short decode {i}');dec=Image.frombytes('RGB',SIZE,buf);del buf
            target,ref,alpha,r=render(i,painting,fg,leak);t,z,k,bx,by,_=map_at(i)
            err=C.difference(dec,target); r['decoded_composite_rgb_mae']=mean(err)
            clean=alpha.point(lambda v:0 if v else 255);d=ImageDraw.Draw(clean);d.rectangle((math.floor((LEAK[0]-bx)*k)-3,math.floor((LEAK[1]-by)*k)-3,math.ceil((LEAK[2]-bx)*k)+3,H),fill=0)
            r['visible_unlit_excluded_paint_rgb_mae']=mean(C.difference(dec,ref),clean)
            r['unencoded_clean_pixels_max_rgb_error']=max(max(c) for c in ImageStat.Stat(C.difference(target,ref),clean).extrema);require(r['unencoded_clean_pixels_max_rgb_error']==0,'Unexpected alteration outside permitted layers')
            luma=dec.convert('L'); orig=ref.convert('L'); lum_target=target.convert('L');probe_error=[]
            low_ref=ref.resize((W//4,H//4),Image.Resampling.BOX)
            def rgbdist(img):
                rr,gg,bb=C.difference(img.resize(low_ref.size,Image.Resampling.BOX),low_ref).split();return C.lighter(C.lighter(rr,gg),bb)
            diff=rgbdist(dec); target_diff=rgbdist(target)
            gx,gy=round((1342-bx)*k),round((1031-by)*k)
            for name,img in [('decoded',dec),('original',ref)]:
                red,green,_=ImageStat.Stat(img.crop((gx-3,gy-2,gx+4,gy+3))).mean;r[name+'_floor_green_minus_red']=round(green-red,2)
            # Find the actual inward silhouette boundary from decoded-minus-clean-paint pixels.
            # Compare 4x4 averaged colours, then erode by 1 cell to suppress codec noise.
            for side in ('left','right'):
                b=(0,0,124,H//4) if side=='left' else (174,0,W//4,H//4)
                edgevals=[]
                for img in (diff,target_diff):
                    bb=img.crop(b).point(lambda v:255 if v>24 else 0).filter(ImageFilter.MinFilter(3)).getbbox()
                    edgevals.append((4*(bb[2]+b[0])-1 if side=='left' else 4*(bb[0]+b[0])) if bb else (-1 if side=='left' else W))
                r[side+'_decoded_inner_contour_x'],r[side+'_reference_inner_contour_x']=edgevals;probe_error.append(abs(edgevals[0]-edgevals[1]))
                s=r[side+'_scale']; lx=r[side+'_inner_x']+((-413+292) if side=='left' else 177)*s; top=(-10-86*t) if side=='left' else (-14-80*t)
                r[side+'_decoded_face_span_y']=''
                if 15<lx<W-15:
                    f1,f2=[registration(luma,lum_target,(lx,top+y*s)) for y in (183,242)];r[side+'_decoded_face_span_y']=f2[1]-f1[1];require(abs(f2[1]-f1[1]-59*s)<4,'Face scale mismatch')
            centres=[registration(luma,orig,((x-bx)*k,(896-by)*k)) for x in (1225,1463)];r['decoded_jamb_span_px']=centres[1][0]-centres[0][0];r['paint_jamb_span_px']=round(238*k,3)
            require(abs(r['decoded_jamb_span_px']-238*k)<4,f'Jamb registration {i}');require(r['decoded_composite_rgb_mae']<4 and r['visible_unlit_excluded_paint_rgb_mae']<4,f'Decoded frame {i}: {r}')
            if rows:
                prev=rows[-1]; require(r['camera_zoom']>=prev['camera_zoom'] and r['left_inner_x']<=prev['left_inner_x'] and r['right_inner_x']>=prev['right_inner_x'] and all(r[s+'_scale']>=prev[s+'_scale'] for s in ('left','right')),'Reverse transform')
                require(r['left_decoded_inner_contour_x']<=prev['left_decoded_inner_contour_x'] and r['right_decoded_inner_contour_x']>=prev['right_decoded_inner_contour_x'] and r['decoded_jamb_span_px']>=prev['decoded_jamb_span_px'],'Reversal in decoded image')
            require(max(probe_error)<=8,'Strong silhouette does not match source')
            thumb(allframes,dec,(i%10)*160,(i//10)*110,160,88,f'{i:03d}');
            if i in (0,24,48,72,96):
                n=(0,24,48,72,96).index(i)+1;thumb(board,dec,12+(n%2)*652,48+(n//2)*386,640,352,f'DECODED {i:03d}   /   {i/FPS:.2f} s   /   {z:.2f}x')
            rows.append(r);del dec,ref,target,alpha,luma,orig,diff,lum_target,img,err,clean,target_diff
        require(not proc.stdout.read(1) and proc.wait()==0,'Trailing or broken decode')
    require(rows[-1]['left_decoded_inner_contour_x']==-1 and rows[-1]['right_decoded_inner_contour_x']==W,'Wardens not clear at finish')
    require(rows[0]['decoded_floor_green_minus_red']-rows[-1]['decoded_floor_green_minus_red']>100,'Threshold leak did not extinguish')
    board.save(OUT/'review.jpg',quality=94,subsampling=0);allframes.save(OUT/'all-frames.jpg',quality=90)
    with (OUT/'frames.csv').open('w',newline='',encoding='utf8') as f: w=csv.DictWriter(f,fieldnames=rows[0]);w.writeheader();w.writerows(rows)
    summary={'sources':pins,'clip_sha256':sha(MOV),'python':platform.python_version(),'pillow':PIL_VERSION,'ffmpeg':sp.check_output([ff,'-version'],text=True).splitlines()[0], 'video':{key:stream[key] for key in ('codec_name','pix_fmt','width','height','avg_frame_rate','duration','time_base','duration_ts','nb_read_frames')},'constant_sample_duration_ticks':1000,'audio_streams':0,'worst_composite_rgb_mae':max(r['decoded_composite_rgb_mae'] for r in rows),'worst_clean_paint_rgb_mae':max(r['visible_unlit_excluded_paint_rgb_mae'] for r in rows),'max_contour_error_px':max(abs(r[s+'_decoded_inner_contour_x']-r[s+'_reference_inner_contour_x']) for r in rows for s in ('left','right')),'first_both_clear':next(r['frame'] for r in rows if r['left_decoded_inner_contour_x']==-1 and r['right_decoded_inner_contour_x']==W)}
    summary['first_no_strong_decoded_contours']=summary.pop('first_both_clear');summary['first_both_alpha_clear']=next(r['frame'] for r in rows if not (r['left_visible_alpha_pixels'] or r['right_visible_alpha_pixels']))
    (OUT/'receipt.json').write_text(json.dumps(summary,indent=2)+'\n',encoding='utf8');print(json.dumps(summary,indent=2))

def main():
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('--traveler',type=Path,default=DEFAULT);a.add_argument('--verify-only',action='store_true');args=a.parse_args()
    ff,probe=shutil.which('ffmpeg'),shutil.which('ffprobe');require(ff and probe,'Put ffmpeg and ffprobe on PATH')
    images,pins=load(args.traveler);painting=images.pop('portal');fg={k:grade(v,k=='right').convert('RGBa') for k,v in images.items()};del images;leak=unlit(painting)
    if not args.verify_only: encode(ff,painting,fg,leak)
    audit(ff,probe,painting,fg,leak,pins)

if __name__=='__main__':main()
