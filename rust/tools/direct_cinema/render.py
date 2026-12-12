"""From checkout: py -3.11 -B rust/tools/direct_cinema/render.py menu steppe locations cards flashbacks"""
from pathlib import Path
import sys,json,hashlib,subprocess,importlib
from publication import batch,checked,shot_name,source_path
import numpy as np
import cv2 as cv
cv.setNumThreads(1)
ROOT=Path(__file__).resolve().parents[3]
DEST=ROOT/'assets/cinematics'
SIZES={'menu':1,'steppe':3,'locations':31,'cards':17,'flashbacks':6}
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def inventory(group):
    if group not in SIZES: raise ValueError(group)
    base=Path('art/setpieces/wan/steppe' if group=='steppe' else 'art/wan/'+group)
    shots=json.loads(checked(ROOT,ROOT/base/'shots.json').read_text(encoding='utf-8-sig'))
    assert len(shots)==len({s['name'] for s in shots})==SIZES[group]
    for s in shots:
        name=shot_name(s['name'])
        expected=(base if group in ('steppe','menu') else base/'plates')/(name+('_start' if group=='steppe' else '')+'.png')
        if group=='steppe' and Path(s['image']).name==expected.name:
            # Historical Steppe paths are absolute. Only use the local PNG.
            s['image']=expected.as_posix()
        if s['image']!=expected.as_posix():raise ValueError(name)
        s['source_sha256']=sha(checked(ROOT,ROOT/expected))
    if group=='cards':
        entries=json.loads(source_path(ROOT,'art/wan/cards/placement.json').read_bytes())
        for s in shots:
            entry,=[x for x in entries if x['name']==s['name']]
            s['cue']=entry['cue'];s['stage']=entry['stage']
    return shots

def decode(path,n):
    cap=cv.VideoCapture(str(path));assert cap.isOpened() and cap.get(cv.CAP_PROP_FPS)==24
    changes=[];samples=[];i=0
    while True:
        ok,f=cap.read()
        if not ok:break
        assert f.shape==(704,1280,3)
        gray=cv.cvtColor(f,cv.COLOR_BGR2GRAY)
        if i==0:first=gray
        else:changes.append(cv.mean(cv.absdiff(gray,prev))[0])
        prev=gray
        if i in (0,n//4,n//2,3*n//4,n-1):samples.append(cv.resize(f,(256,141),interpolation=cv.INTER_AREA))
        i+=1
    cap.release();assert i==n and max(changes)>0,(path,i,n)
    return dict(zip(('head','peak','tail','wrap'),[round(float(k),6) for k in (changes[0],max(changes),changes[-1],cv.mean(cv.absdiff(first,prev))[0])])),np.hstack(samples)

def render(group,shot,mod,work,lossless=False):
    loop=group!='flashbacks' and shot.get('cue','ambient') in ('ambient','round_index')
    n=shot['length']-int(group!='flashbacks')
    dst=work/(shot_name(shot['name'])+'.mp4')
    tmp=dst.with_suffix('.pending.mp4');frame=mod.make(ROOT,shot)
    cmd='ffmpeg -v error -y -f rawvideo -pix_fmt bgr24 -s 1280x704 -r 24 -i - -an -c:v libx264 -threads 2 -preset veryfast -qp 11 -pix_fmt yuv420p -movie_timescale 24000 -video_track_timescale 24000 -movflags +faststart'.split()
    if lossless:
        cmd[cmd.index('-qp')+1]='0'
        cmd[cmd.index('-threads')+1]='1'
        cmd[1:1]=['-filter_threads','1','-filter_complex_threads','1']
    with subprocess.Popen(cmd+[str(tmp)],stdin=subprocess.PIPE) as proc:
        assert proc.stdin is not None
        for i in range(n):
            arr=frame(i/(n if loop else n-1));assert arr.dtype==np.uint8 and arr.shape==(704,1280,3)
            proc.stdin.write(arr.tobytes())
    assert proc.returncode==0
    if shot['name']=='lore_iron_heartbeat':
        import heartbeat
        wav=heartbeat.source(ROOT)
        mux=dst.with_suffix('.sound.mp4')
        subprocess.run(['ffmpeg','-v','error','-y','-i',tmp,'-i',wav,'-map','0:v:0','-map','1:a:0','-c:v','copy','-c:a','aac','-b:a','192k','-movie_timescale','24000','-video_track_timescale','24000','-movflags','+faststart',mux],check=True)
        mux.replace(tmp)
    data,board=decode(tmp,n);assert sha(ROOT/shot['image'])==shot['source_sha256']
    tmp.replace(dst);print(dst.name,n,data,flush=True)
    meta={k:shot[k] for k in ('stage','cue') if k in shot}
    return dict(name=shot['name'],path=(DEST/group/dst.name).relative_to(ROOT).as_posix(),source=shot['image'],source_sha256=shot['source_sha256'],sha256=sha(dst),frames=n,fps=24,loop=loop,luma_mae=data,**meta),board

if __name__=='__main__':
    for group in sys.argv[1:] or SIZES:
        mod=importlib.import_module({'cards':'cards_motion','flashbacks':'lore_motion'}.get(group,'atmosphere'))
        assert mod.__file__
        shots=inventory(group);code=sha(Path(mod.__file__));rows=[];boards=[]
        with batch(ROOT,DEST/group,'index.json') as work:
            for shot in shots:
                row,board=render(group,shot,mod,work);rows.append(row);boards.append(board)
            assert code==sha(Path(mod.__file__))
            (work/'index.json').write_text(json.dumps(dict(renderer=mod.__name__,renderer_sha256=code,shots=rows),indent=2)+'\n',encoding='utf8')
            for i in range(0,len(boards),7):
                if not cv.imwrite(str(work/f'proof-{i//7}.jpg'),np.vstack(boards[i:i+7])):raise OSError('proof board')
