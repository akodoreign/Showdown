"""Offline acceptance of actual files; checks independent of recipe execution. Never queues Wan."""
import hashlib,json,re
from pathlib import Path
from PIL import Image,ImageChops,ImageStat
H=Path(__file__).resolve().parent;R=H.parents[2]
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def require(check,msg):
    if not check:raise ValueError(msg)
def verify():
    rows=json.loads((H/'placement.json').read_text());shots=json.loads((H/'shots.json').read_text());stages=set(json.loads((R/'assets/stages/stages.json').read_text()));seen=set();seeds=set(); sha_cache={};report=[]
    require(len(rows)==len(shots) and {r['stage'] for r in rows}==stages,'incomplete roster')
    for row,shot in zip(rows,shots):
        name=shot['name']; require(name==row['name'] and re.fullmatch(r'card_[a-z0-9_]+',name) and name not in seen,'invalid name');seen.add(name)
        require(shot['seed'] not in seeds and shot['length'] in (97,121) and shot['width']==1280 and shot['height']==704 and 'shortcut' in shot['negative'].split(', ') and 'painterly' in shot['prompt'].lower(),'bad shot');seeds.add(shot['seed'])
        def resolve(p):
            require(not Path(p).is_absolute() and (R/p).resolve().is_relative_to(R),'non-repo path');return R/p
        src=resolve(row['source']); plate=resolve(shot['image']);mask=resolve(row['subject_matte']);
        for p,k in [(src,'source_sha256'),(plate,'plate_sha256'),(mask,'matte_sha256')]:
            if p not in sha_cache:sha_cache[p]=digest(p)
            require(sha_cache[p]==row[k],f'{name}: hash drift {p}')
        with Image.open(src) as srcim,Image.open(plate) as im,Image.open(mask) as m:
            box=row['source_crop_xyxy'];l,t,r,b=box;require(0<=l<r<=srcim.width and 0<=t<b<=srcim.height and (r-l)*11==(b-t)*20,'crop/aspect');require(im.mode=='RGB' and m.mode=='L' and im.size==m.size==(1280,704),'shape/type');require(m.histogram()[0]>0 and sum(m.histogram()[60:])>0,'empty or opaque matte');require(list(m.getbbox() or ())==row['subject_bbox_xyxy'],'bbox drift'); coverage=ImageStat.Stat(m).mean[0]/255;require(.0008<coverage<.65,'matte coverage'); bg=srcim.convert('RGB').crop(box).resize(im.size,Image.Resampling.LANCZOS);delta=ImageChops.difference(im,bg);outside=ImageChops.multiply(delta,Image.merge('RGB',(m.point(lambda v:255 if not v else 0),)*3));require(not outside.getbbox(),'unmasked static pixels changed');require(max(ImageStat.Stat(delta).mean)>.035,'no drawn subject');require(min(ImageStat.Stat(im.resize((160,88))).stddev)>4,'flat plate');
            # Preserve the two observed paint-space pole tips and visible shaft spans independently.
            if row['stage']=='unicorn_steppe':
                px,tip,foot=row['source_pole_x_y1_y2'];require(l<px<r and t<=tip<b and ((min(b,foot)-tip)*704/(b-t))>=500,'pole too small in start frame');require(row['source_pole_x_y1_y2'] in [[54,431,655],[260,387,668]],'unrecognized pilot pole');
            report.append({'name':name,'mask_area_percent':round(coverage*100,3),'frame_size':list(im.size),'foreground_bbox':list(m.getbbox() or ())})
    require(not any(a!=b and b.startswith(a) for a in seen for b in seen),'prefix collision in renderer resume logic')
    require(sum(r['stage']=='unicorn_steppe' for r in rows)>=2,'separate banner cards required');return {'stage_count':len(stages),'shot_count':len(shots),'cards':report}
if __name__=='__main__':print(json.dumps(verify(),indent=2))
