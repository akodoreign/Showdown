"""Local illustrated full-body worker. Guides are conditioning, not rendered assets."""
from ram_mode import reserve
import hashlib
import io
import json
import os
import time
import uuid
from urllib.parse import urlencode
from urllib.request import Request, urlopen
import math
import re
import psutil
from pathlib import Path

from PIL import Image, ImageDraw, ImageStat

SIZE = (832, 1216)
BG = (150, 151, 154)

# Cheek landmarks in the 600px neutral portraits (not hair/armor pixels).
CHEEK = dict(rensei=(186,236), akuro=(208,212), chihaya=(222,224),
             gendo=(194,207), haruki=(202,283), katsuo=(190,265),
             mitsue=(193,211), natsuko=(191,241), sachiko=(217,183),
             sayo=(218,205), shizue=(224,271), shogen=(179,242),
             tamotsu=(166,231), yasurugi=(230,224), yosai=(214,157))


def _complexion(figure, bust, fighter):
    x,y = (round(c*bust.height/600) for c in CHEEK[fighter])
    cheek = ImageStat.Stat(bust.crop((x-4,y-4,x+5,y+5))).median[:3]
    w,h = figure.size
    # Bounded color transfer: maintain the named figure's original complexion,
    # tattoo values and facial linework, not the lighting of the portrait.
    src = ImageStat.Stat(figure.crop((w//2-3, h//4, w//2+4,h//4+7))).median[:3]
    bands = figure.split()
    rgb = [band.point(lambda p, d=max(-14,min(14,(b-a)*.21)): round(p+d*p/255))
           for band,a,b in zip(bands,src,cheek)]
    return Image.merge('RGBA', (*rgb,bands[3]))


def _dressed(figure, fighter):
    # The approved inputs are aligned, transparent barefoot A poses. Preserve their
    # own silhouettes, head, hands and feet; do not draw a replacement physique.
    alpha = figure.getchannel('A').point(lambda x: 0 if x < 100 else min(255, 2*x))
    box = alpha.getbbox()
    if box is None:
        raise ValueError('empty figure')
    figure = figure.crop(box)
    alpha = alpha.crop(box)
    w, h = figure.size
    draw = ImageDraw.Draw(figure)
    # Anchor the high collar at the neck's narrowest row, not at a generic jaw.
    neck = min(range(int(h*.123), int(h*.18)), key=lambda y: sum(alpha.crop((0,y,w,y+1)).tobytes()) )
    # Broad necks and full beards do not have a narrow neck row. Lower the
    # center collar beneath the actual beard/chin while covering the shoulders.
    chin={'shogen':.202,'tamotsu':.180,'yosai':.171}.get(fighter, .157)
    # Shading follows the individual outline. Replace (rather than multiply)
    # skin/underwear RGB, so bare anatomical detail cannot show through cloth.
    for y in range(neck, int(.933*h)):
        v = y/h
        row = alpha.crop((0,y,w,y+1)).tobytes()
        start = 0
        while start < w:
            while start < w and not row[start]:
                start += 1
            end = start
            while end < w and row[end]:
                end += 1
            if end > start and (v < .28 or v > .63 or start < w*.65 and end > w*.35):
                for x in range(start, end):
                    if v < chin and v < chin-.045*(abs(x-w*.5)/(.115*w))**2:
                        continue
                    u = (x-start+.5)/(end-start)
                    light = math.sin(math.pi*u)**.7
                    seam = 6 if .35 < v < .355 or .413 < v < .418 else 0
                    draw.point((x,y), (int(32+18*light)-seam, int(38+20*light)-seam, int(70+34*light)-seam, 255))
            start = end+1
    figure.putalpha(alpha)
    return figure


def _sha(raw):
    return hashlib.sha256(raw).hexdigest()


def _sources(job):
    f = job['fighter']
    ref, bust = Path(job['reference']), Path(job['bust'])
    if f not in CHEEK or ref.name != f+'-reference.png' or bust.name != 'neutral.png' or bust.parent.name != f:
        raise ValueError('expected named figure and matching neutral bust')
    if (any(type(job[k]) is not int for k in ('seed','item','version')) or
            not 0 <= job['seed'] < 2**64 or min(job['item'],job['version']) < 1):
        raise ValueError('invalid job integers')
    a,b = ref.read_bytes(),bust.read_bytes()
    if _sha(a) != job['art_sha256'] or ('bust_sha256' in job and _sha(b) != job['bust_sha256']):
        raise ValueError('source SHA-256 mismatch')
    return a,b


def _guide(job, art, portrait):
    with Image.open(io.BytesIO(art)) as src, Image.open(io.BytesIO(portrait)) as bust:
        if src.format != 'PNG' or bust.format != 'PNG' or 'A' not in src.getbands() or src.getchannel('A').getextrema()[0] != 0:
            raise ValueError('expected named transparent figure PNG and neutral bust PNG')
        body = _dressed(_complexion(src.convert('RGBA'), bust, job['fighter']),job['fighter'])
    scale = min((SIZE[0]-96)/body.width, (SIZE[1]-128)/body.height)
    body = body.resize((round(body.width*scale),round(body.height*scale)), Image.Resampling.LANCZOS)
    canvas = Image.new('RGB', SIZE, BG)
    canvas.paste(body, ((SIZE[0]-body.width)//2,(SIZE[1]-body.height)//2), body)
    buf = io.BytesIO()
    canvas.save(buf,format='PNG')
    return buf.getvalue()


def _atomic(path, raw):
    tmp=path.with_name(path.name+'.'+uuid.uuid4().hex+'.tmp')
    try:
        with tmp.open('xb') as file:
            file.write(raw); file.flush(); os.fsync(file.fileno())
        tmp.replace(path)
    finally:
        tmp.unlink(missing_ok=True)


def prepare(job: dict, folder: Path) -> Path:
    raw=_guide(job,*_sources(job))
    folder=Path(folder); folder.mkdir(parents=True,exist_ok=True)
    path=folder/'guide.png'
    if not path.exists() or path.read_bytes()!=raw: _atomic(path,raw)
    return path


LOCK = Path.home()/'AppData/Local/hermes/cache/scratch/showdown-heavy-queue/heavy.lock'


def _guard(job, folder, *, resume=False):
    # The orchestrator, not this worker, owns acquisition and release. The
    # process encoded in the tag is the parent worker, not heavyq.py's PID.
    try:
        tag = json.loads(LOCK.read_bytes())['job']
    except (OSError,KeyError,ValueError) as e:
        raise RuntimeError('missing or invalid parent heavy lock') from e
    expected = str(job['id']) if 'id' in job else r'[0-9]+'
    if not re.fullmatch('line34-'+expected+'-reference-'+str(os.getpid()),tag):
        raise RuntimeError('foreign heavy lock')
    if resume: return  # do not block RAM supervision of an already running prompt
    if psutil.disk_usage(str(folder)).free < 36*2**30: raise RuntimeError('disk reserve')
    if psutil.virtual_memory().available < reserve(10*2**30): raise RuntimeError('RAM reserve')
    if any((p.info['name'] or '').lower() in {'cargo.exe','rustc.exe','nvcc.exe','blender.exe'}
           for p in psutil.process_iter(['name'])): raise RuntimeError('competing heavy process')


def _validate_output(raw, guide):
    # Conservative palette/layout gate, not a semantic or artistic approval.
    # Compare against this fighter's garment footprint in six anatomical bands.
    with Image.open(io.BytesIO(raw)) as im, Image.open(io.BytesIO(guide)) as ref:
        if im.format != 'PNG' or im.size != SIZE or im.n_frames != 1: raise ValueError('invalid output PNG')
        im = im.convert('RGB'); ref = ref.convert('RGB')
        # Score only warm, exposed crown pixels from this guide: do not count
        # Yosai's blue markings, highlights, outlines or gray backdrop as hair.
        total=matched=0
        for y in range(78,108,2):
            for x in range(365,468,2):
                r,g,b=ref.getpixel((x,y))
                if r<90 or r-g<8 or g-b<3: continue
                rr,gg,bb=im.getpixel((x,y)); total+=1
                matched += rr-gg>4 and gg-bb>=0 and max(abs(r-rr),abs(g-gg),abs(b-bb))<77
        if total<12 or matched/total<.55: raise ValueError('bare scalp not verified; hold for review')
        for lo,hi in ((.23,.28),(.28,.34),(.34,.41),(.42,.49),(.55,.70),(.72,.86)):
            need=covered=bare=0
            for y in range(int(SIZE[1]*lo),int(SIZE[1]*hi),4):
                for x in range(SIZE[0]//4,3*SIZE[0]//4,4):
                    r,g,b=ref.getpixel((x,y))
                    if not (b>1.35*r and b>1.15*g): continue
                    r,g,b=im.getpixel((x,y));need+=1
                    covered += b>r*1.10 and b>g*1.04
                    bare += r>g*1.05 and g>b*1.025 and r>70
            if not need or covered/need < .72 or bare/need > .07:
                raise ValueError('clothing coverage not verified; hold for review')


CHECKPOINT = 'NoobAI-XL-v1.1.safetensors'
# Likeness notes read from the named neutral bust and barefoot figure together.
TRAITS = {
    'rensei': 'slender man, narrow shoulders, pale complexion, clear blue eyes, fine pale brows, tapered chin, composed gaze',
    'gendo': 'lean long-limbed man, light warm complexion, green irises, narrow eyes, fine jaw, pensive expression',
    'haruki': 'slim athletic man, warm peach complexion, amber brown eyes, rounded cheeks, earnest brow',
    'natsuko': 'athletic woman, muscular legs, golden tan skin, reddish brown eyes, thick dark eyebrows, determined face',
    'shizue': 'athletic woman, fair warm skin, amber gold eyes, soft jaw, quiet smile',
    'mitsue': 'slender woman, pale ivory skin, sharp red eyes, narrow chin, knowing half smile',
    'sachiko': 'strong athletic woman, powerful thighs, warm copper skin, amber eyes, wide confident smile',
    'sayo': 'lean athletic woman, sun-browned complexion, brown eyes, freckles across cheeks and nose, gentle smile',
    'tamotsu': 'broad heavily muscled mature man, thick neck, full dark brown beard and mustache, lively brows, warm tan skin',
    'yosai': 'tall muscular man, deep bronze skin, blue eyes, sweeping blue tattoos on bare scalp face neck and forearms, serene smile',
    'akuro': 'athletic man, pale warm skin, hooded dark eyes, long straight nose, pronounced jaw, distant expression',
    'chihaya': 'slim athletic woman, fair peach skin, dark grey eyes, tapered jaw, guarded expression',
    'katsuo': 'muscular man, bronze complexion, narrow dark eyes, thick angled brows, angular cheekbones, stern mouth',
    'shogen': 'elderly broad muscular man, silver beard and mustache, thick white brows, weathered bronze skin, furrowed brow',
    'yasurugi': 'lean muscular man, warm light tan complexion, narrow grey eyes, sharp chin, strong brow, reserved expression',
}


def build_graph(job, name):
    pos = ('full body, solo adult Japanese '+TRAITS[job['fighter']]+', (bald head, smooth bare scalp:1.35), '
           '(opaque indigo high-neck athletic top and matching full-length leggings:1.35), fully clothed, '
           'front view, neutral A pose, hands away from hips, fingers separated, barefoot, entire crown to soles, '
           'mature proportions, single continuous figure, clean anime game illustration, expressive ink contours, '
           'layered cel shading, soft even daylight, flat neutral gray background')
    neg = ('shortcut, nude, naked, nsfw, child, teen, bare chest, exposed stomach, navel, nipples, underwear, bikini, '
           'cleavage, transparent clothing, body paint clothing, shorts, skirt, scalp hair, hair strands, stubble on scalp, '
           'bangs, ponytail, wig, headband, helmet, armor, weapon, glasses, jewelry, boots, socks, scenery, '
           'text, watermark, multiple views, cropped feet, cropped head, extra limbs, fused hands, photorealism')
    def node(t, **kw): return {'class_type':t,'inputs':kw}
    return {
        '1': node('CheckpointLoaderSimple',ckpt_name=CHECKPOINT), '2': node('LoadImage',image=name),
        '3': node('VAEEncode',pixels=['2',0],vae=['1',2]),
        '4': node('CLIPTextEncode',text=pos,clip=['1',1]), '5': node('CLIPTextEncode',text=neg,clip=['1',1]),
        '6': node('KSampler',model=['1',0],positive=['4',0],negative=['5',0],latent_image=['3',0],
                  seed=job['seed'],steps=32,cfg=5.5,sampler_name='dpmpp_2m',scheduler='karras',denoise=.48),
        '7': node('VAEDecode',samples=['6',0],vae=['1',2]),
        '8': node('PreviewImage',images=['7',0]),  # only validated bytes enter the production folder
    }


def _http(route, data=None, port=8188, content_type='application/json'):
    req=Request(f'http://127.0.0.1:{port}/'+route,data=data,headers={'Content-Type':content_type})
    with urlopen(req,timeout=30) as response: return response.read()


def _api(route, data=None, port=8188):
    return json.loads(_http(route,None if data is None else json.dumps(data).encode(),port) or b'{}')


def _queue(port):
    q=_api('queue',port=port)
    keys=('queue_running','queue_pending')
    if not isinstance(q,dict) or not all(isinstance(q.get(k),list) for k in keys):
        raise ValueError('invalid Comfy queue response')
    return tuple({r[1] for r in q[k]} for k in keys)


def _idle():
    return all(not any(_queue(port)) for port in (8188,8189))


def _upload(raw,name):
    boundary=uuid.uuid4().hex
    body=(f'--{boundary}\r\nContent-Disposition: form-data; name="image"; filename="{name}"\r\n'
          'Content-Type: image/png\r\n\r\n').encode()+raw+f'\r\n--{boundary}--\r\n'.encode()
    r=json.loads(_http('upload/image',body,content_type='multipart/form-data; boundary='+boundary))
    if r.get('type')!='input' or r.get('subfolder')!='' or r['name']!=name:
        raise ValueError('unexpected upload identity')
    if _http('view?'+urlencode(dict(filename=name,type='input',subfolder=''))) !=raw:
        raise ValueError('uploaded guide hash mismatch')


def _save(path, obj):
    _atomic(path,json.dumps(obj,sort_keys=True,indent=2).encode())


def _wait(pid, state, receipt):
    deadline=time.monotonic()+900; absent=0
    while time.monotonic()<deadline:
        h=_api('history/'+pid).get(pid)
        if h is not None: return h
        running,pending=_queue(8188)
        if pid not in running|pending:
            absent+=1
            if absent>=4: raise RuntimeError('prompt absent; reconcile '+pid+'; not resubmitting')
        else:
            absent=0
            if state.get('interrupted') or psutil.virtual_memory().available<reserve(8.6*2**30):
                state['interrupted']=True; _save(receipt,state)
                if pid in running: _api('interrupt',{'prompt_id':pid})
                elif pid in pending: _api('queue',{'delete':[pid]})
        time.sleep(.5)
    raise TimeoutError('reference still pending; resume '+pid)


def generate(job: dict, folder: Path) -> Path:
    """Submit once or recover by pre-journaled UUID. Requires caller's heavy slot.

    A timeout is not permission to resubmit. A changed job needs a new version
    folder. A valid completed receipt can be read entirely offline.
    """
    folder=Path(folder); art,bust=_sources(job); raw=_guide(job,art,bust)
    folder.mkdir(parents=True,exist_ok=True)
    guide=folder/'guide.png'; pin=folder/'guide.sha'; digest=_sha(raw)
    if guide.exists() and guide.read_bytes()!=raw or pin.exists() and pin.read_text().strip()!=digest:
        raise ValueError('guide lineage mismatch')
    if not guide.exists(): _atomic(guide,raw)
    identity={k:job[k] for k in ('fighter','item','version','seed','art_sha256')}
    identity.update(bust_sha256=_sha(bust),guide_sha256=digest)
    out=folder/'reference.png'; receipt=folder/'reference-receipt.json'; hist=folder/'reference-history.json'
    if receipt.exists():
        state=json.loads(receipt.read_bytes());pid=state['prompt_id']
        if str(uuid.UUID(pid))!=pid or identity!=state['identity']: raise ValueError('reference lineage mismatch')
        graph=build_graph(job,'line34_'+pid+'_'+digest+'.png')
        if graph!=state['graph']: raise ValueError('graph lineage mismatch')
        if 'output_sha256' in state:
            if not out.is_file() or _sha(out.read_bytes())!=state['output_sha256']: raise ValueError('reference output hash mismatch')
            return out
        _guard(job,folder,resume=True)
    else:
        if out.exists() or hist.exists(): raise ValueError('untracked reference; reconcile before submission')
        _guard(job,folder)
        if not _idle(): raise RuntimeError('Comfy queues not idle')
        if CHECKPOINT not in _api('models/checkpoints'): raise RuntimeError('missing '+CHECKPOINT)
        pid=str(uuid.uuid4()); name='line34_'+pid+'_'+digest+'.png'
        _upload(raw,name);graph=build_graph(job,name)
        _guard(job,folder)
        if not _idle(): raise RuntimeError('Comfy queues not idle')
        state={'identity':identity,'graph':graph,'prompt_id':pid}
        # Exclusive write-ahead intent: ambiguous POSTs, competing callers and
        # even a torn local write fail closed rather than running a second job.
        try:
            with receipt.open('xb') as f:
                f.write(json.dumps(state,sort_keys=True,indent=2).encode());f.flush();os.fsync(f.fileno())
        except FileExistsError as e:
            raise RuntimeError('concurrent reference submission; resume receipt') from e
        reply=_api('prompt',{'prompt':graph,'prompt_id':pid,'client_id':pid})
        if reply.get('prompt_id')!=pid: raise RuntimeError('server did not honor prompt ID; reconcile receipt')
    h=_wait(pid,state,receipt)
    if h['prompt'][1:3]!=[pid,graph]: raise ValueError('history lineage mismatch')
    _save(hist,h)
    try:
        if state.get('interrupted') or h['status']['status_str']!='success' or h['status']['completed'] is not True:
            raise RuntimeError('reference failed or interrupted; inspect '+str(hist))
        record,=h['outputs']['8']['images']
        if record['type']!='temp' or not record['filename'].endswith('.png'): raise ValueError('unexpected preview')
        data=_http('view?'+urlencode({k:record[k] for k in ('filename','type','subfolder')}))
        _validate_output(data,raw)
        _atomic(out,data);state['output_sha256']=_sha(data);_save(receipt,state)
    finally:
        if _idle(): _api('free',{'unload_models':True,'free_memory':True})
    return out
