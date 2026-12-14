"""Build authoring plates, alpha and source-registered recipes, without a model or network."""
import io,json,hashlib,re
from pathlib import Path
import resvg_py
from PIL import Image,ImageChops,ImageDraw,ImageFilter,ImageOps
from cards import cards,OVERRIDE
from verify import verify
H=Path(__file__).resolve().parent;R=H.parents[2];SIZE=(1280,704)
def savej(name,obj): (H/name).write_text(json.dumps(obj,indent=2)+'\n',encoding='utf-8')
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rel(p):return p.relative_to(R).as_posix()
def main():
    stages=json.loads((R/'assets/stages/stages.json').read_text());rows=[];shots=[];boards=[]
    for i,(stage,key,cue,layer,(x,y,w),motif,motion) in enumerate(cards()):
        name='card_'+key;src=R/OVERRIDE.get(key,f'art/backdrops/{stage}_{stages[stage]["seed"]}.png');box=(x,y,x+w,y+w*11//20)
        with Image.open(src) as im:
            sw,sh=im.size;bg=im.convert('RGB').crop(box).resize(SIZE,Image.Resampling.LANCZOS)
        # Use three painted tonal planes instead of flat vector fills; colour remains local to the motif.
        defs=''
        for col in sorted(set(re.findall(r'fill="(#[0-9a-fA-F]{6})"',motif))):
            rgb=bytes.fromhex(col[1:]);tone=lambda k:'#'+''.join(f'{min(255,round(v*k)):02x}' for v in rgb)
            ident='g'+col[1:];defs+=f'<linearGradient id="{ident}" x1="5%" y1="0%" x2="86%" y2="100%"><stop stop-color="{tone(1.11)}"/><stop offset=".48" stop-color="{col}"/><stop offset="1" stop-color="{tone(.69)}"/></linearGradient>'
            motif=motif.replace('fill="'+col+'"','fill="url(#'+ident+')"')
        motif='<defs>'+defs+'</defs>'+motif
        xml=f'<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="704" viewBox="0 0 640 352">{motif}</svg>'
        fg=Image.open(io.BytesIO(resvg_py.svg_to_bytes(svg_string=xml))).convert('RGBA');mask=fg.getchannel('A').filter(ImageFilter.GaussianBlur(0.52));paint=fg.convert('RGB');paint=Image.blend(paint,ImageChops.soft_light(paint,ImageOps.grayscale(bg).convert('RGB')),0.29)
        if key=='shoji_foxes':
            # Keep original dark mullions in FRONT of the puppet; suppress outside the window aperture.
            paper=bg.getchannel('R').point(lambda v:round(max(0,min(1,(v-80)/96))*255));ap=Image.new('L',SIZE);ImageDraw.Draw(ap).rectangle((110,198,934,390),fill=255);mask=ImageChops.multiply(mask,ImageChops.multiply(paper,ap))
        # No bloom, moving camera, or source-wide recolor. Transparent subject mask alone changes pixels.
        out=Image.composite(paint,bg,mask);plate=H/'plates'/f'{name}.png';mp=H/'mattes'/f'{name}.png';plate.parent.mkdir(exist_ok=True);mp.parent.mkdir(exist_ok=True);out.save(plate,compress_level=5);mask.save(mp)
        bb=mask.getbbox();assert bb;u=(x+(bb[0]+bb[2])/2*w/1280)/sw;v=(y+bb[3]*(box[3]-y)/704)/sh
        direct='/arena_refs/' not in src.as_posix();anchor=[round(u,6),round(v,6)] if direct else ([.15,.55] if key=='pond_koi' else [.86,.54]);row=dict(name=name,stage=stage,cue=cue,layer=layer,source=rel(src),source_sha256=sha(src),source_wh=[sw,sh],source_crop_xyxy=box,plate=rel(plate),plate_sha256=sha(plate),subject_matte=rel(mp),matte_sha256=sha(mp),subject_bbox_xyxy=bb,registration='source crop on painted layer' if direct else 'diorama water insert; new receiving pond required',proposed_stage_anchor_uv_top_left=anchor,follow=stages[stage]['layers'][layer+'Follow'],matte_role='first-frame subject; not animated alpha');
        if key.startswith('banner_'):row['source_pole_x_y1_y2']=[54,431,655] if key=='banner_outer' else [260,387,668]
        rows.append(row);shots.append(dict(name=name,prompt='Painterly feudal Japan, fixed camera and unchanged brushwork. '+motion,negative='shortcut, camera pan, zoom, cut, moving scenery, new figures, text, duplicated limbs, warped anatomy, jumping poles, flicker, photographic style, watermark',image=rel(plate),width=1280,height=704,length=121 if cue in ('ambient','round_index') and not key.startswith('banner_') else 97,seed=47129000+i*107,steps=20));thumb=out.resize((320,176),Image.Resampling.LANCZOS);boards.append((name,thumb));print(name,bb)
    savej('shots.json',shots);savej('placement.json',rows)
    for j in range(0,len(boards),6):
        page=boards[j:j+6];sheet=Image.new('RGB',(960,((len(page)+2)//3)*202),'#26252a');d=ImageDraw.Draw(sheet)
        for k,(name,im) in enumerate(page):
            x=k%3*320;y=k//3*202;sheet.paste(im,(x,y));d.text((x+6,y+182),name,fill='#eee5da')
        sheet.save(H/f'review-{j//6+1}.jpg',quality=94)
    savej('qa.json',verify())
if __name__=='__main__':main()
