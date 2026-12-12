"""Line34 v001 held-job recovery. Default: local read-only audit, no service calls.

    py -3.11 -B recover37.py --dry-run
    py -3.11 -B recover37.py --apply gendo

Only --apply can contact Comfy or change state. Do not clear a recovery heavy.lock:
if the prompt is unaccounted for the lease is intentionally retained. Re-run the
same explicit --apply to reconcile, never to replay the journaled POST.
"""
from ram_mode import reserve as ram_floor
import argparse
import contextlib
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import sys
import time
from uuid import UUID, uuid4

sys.dont_write_bytecode = True  # The default offline CLI must not create worker caches.

import bake_worker as bake
import reference_worker as ref

ROOT = Path(__file__).resolve().parents[1] / 'Production'
ORIGINAL = {
    'gendo': '3c4e59c8-46d0-4bb6-aff6-f2d2fb3e35dd', 'shizue': 'b8168152-fd84-4cb0-9a4f-8398e2f2b9d3',
    'haruki': 'e5bcb60a-6da1-414a-bf2a-4a30e0034808', 'mitsue': '78275359-c34a-4d1b-bfcc-9c44dcd594ca',
    'tamotsu': '889df722-0ce0-4d43-9458-1f2600c28150', 'sayo': 'bc39ae40-e660-49b8-a564-46085c12f4a4',
    'sachiko': 'a60c57e0-a70d-4d24-ae96-507fbbfd0456', 'katsuo': '3c1924f5-a177-4fae-a55b-2fc1b659758d',
}
GIB = 1 << 30

def need(ok, why):
    if not ok:
        raise ValueError(why)


def sha(p):
    with p.open('rb') as file:
        return hashlib.file_digest(file, 'sha256').hexdigest()


def load(p):
    return json.loads(p.read_bytes())


def db(root, write=False):
    # mode=rw also refuses to create a missing board. Do not call Line(), state() or sync().
    conn = sqlite3.connect((root/'queue.sqlite').resolve().as_uri() + ('?mode=rw' if write else '?mode=ro'), uri=True, timeout=5)
    conn.row_factory = sqlite3.Row
    if write: conn.execute('PRAGMA synchronous=FULL')
    return conn


def row_for(c, fighter):
    r = c.execute('SELECT * FROM jobs WHERE fighter=? AND version=1', (fighter,)).fetchone()
    need(r is not None, 'missing v001 board row')
    return dict(r)


def stage_for(f):
    return 'reference' if f in ('sachiko', 'katsuo') else 'shape'


def recipe(j, stage, pid, digest):
    if stage == 'reference':
        return ref.build_graph(j, 'line34_'+pid+'_'+digest+'.png')
    tag = f"{j['fighter']}_{j['item']}_v1_shape_{pid}"
    return bake.build_graph('shape', tag+'_'+digest+'.png', j['seed'], 'Line34/'+tag, None)


def verdict(r, h, guarded):
    if h is None:
        return 'reconcile-same-id'
    pid = r['prompt_id']
    need(h['prompt'][1:3] == [pid, r['graph']], 'history UUID/graph mismatch')
    s = h['status']; event, detail = s['messages'][-1]
    need(detail['prompt_id'] == pid, 'terminal event UUID mismatch')
    need((s['status_str']=='error' and s['completed'] is False and event in ('execution_error','execution_interrupted')) or
         (s['status_str']=='success' and s['completed'] is True and event=='execution_success'), 'history is not proven terminal')
    if guarded and event=='execution_interrupted' and h['outputs']=={}:
        return 'terminal-guard; needs live gates'
    if not guarded and s['completed'] is True and s['status_str']=='success' and event=='execution_success' and h['outputs']:
        return 'collect-same-id'
    return 'hold'


def pins(d, j, stage):
    need(load(d/'job.json') == j, 'board/job pins changed')
    ref._sources(j)  # validates actual named art and bust bytes against board
    guide = sha(d/'guide.png')
    need((d/'guide.sha').read_text().strip() == guide, 'guide SHA mismatch')
    simple = {k:j[k] for k in ('fighter','item','version','seed')}
    identity = dict(simple, art_sha256=j['art_sha256'], bust_sha256=j['bust_sha256'], guide_sha256=guide)
    result = dict(guide=guide, art=j['art_sha256'], bust=j['bust_sha256'])
    if stage == 'shape':
        prior = load(d/'reference-receipt.json'); src = load(d/'source.json'); ref_hash = sha(d/'reference.png')
        need(prior['identity']==identity and prior['graph']==recipe(j,'reference',prior['prompt_id'],guide)
             and verdict(prior, load(d/'reference-history.json'), prior.get('interrupted',False))=='collect-same-id'
             and src['sha256']==prior['output_sha256']==ref_hash and Path(src['path']).resolve()==(d/'reference.png').resolve(), 'invalid reference predecessor')
        result.update(reference=ref_hash, reference_pid=prior['prompt_id'], plate=sha(d/'plate.png'))
        need(load(d/'mask.json')['accepted'] is True and (d/'plate.sha').read_text().strip()==result['plate'], 'plate/mask pins changed')
        identity = dict(stage='shape', job=simple, plate_sha256=result['plate'])
    return identity, result


def inspect_original(root, f, row):
    stage = stage_for(f); d=root/f/'v001'; j=dict(json.loads(row['spec']),id=row['id'])
    need(j['fighter']==f and j['version']==1 and row['status']=='hold' and row['note'].startswith(stage+':'), 'not this held stage')
    identity, pinned = pins(d,j,stage)
    r=load(d/(stage+'-receipt.json')); pid=ORIGINAL[f]
    need(r['prompt_id']==pid and r['identity']==identity and r['graph']==recipe(j,stage,pid,pinned.get('plate',pinned['guide'])), 'original receipt/recipe mismatch')
    if stage=='shape':
        need(load(d/'shape-graph.json')==r['graph'], 'shape graph mismatch')
    allowed={'job.json','guide.png','guide.sha','reference-receipt.json','reference-history.json','recover37','error-'+stage+'.txt'}
    if stage=='shape':
        allowed.update({'reference.png','source.json','mask.json','plate.sha','plate.png','shape-graph.json','shape-receipt.json','shape-history.json'})
    need(all(p.name in allowed for p in d.iterdir()) and 'files' not in r and 'output_sha256' not in r, 'unexpected/partial artifact in prior attempt')
    hp=d/(stage+'-history.json'); h=load(hp) if hp.exists() else None
    flag=r.get('interrupted' if stage=='reference' else 'guard_tripped',False)
    need(type(flag) is bool,'invalid guard latch')
    action=verdict(r,h,flag)
    return dict(fighter=f, stage=stage, job=j, pins=pinned, receipt=r, history=h, action=action)


def audit(root, f):
    with contextlib.closing(db(root)) as c:
        row=row_for(c,f)
        if row['status'].startswith('recover37:'):
            state=journal(c,row)
            return dict(fighter=f,stage=stage_for(f),action='reconcile-only' if state['intent'] else 'reserved; inspect same attempt',prompt_id=(json.loads(state['intent'])['prompt_id'] if state['intent'] else ORIGINAL[f]))
        a=inspect_original(root,f,row)
        return dict(fighter=f, stage=a['stage'], action=a['action'], prompt_id=ORIGINAL[f])


TABLE = '''CREATE TABLE IF NOT EXISTS recovery37 (
    job_id INTEGER PRIMARY KEY, prior TEXT NOT NULL UNIQUE, token TEXT NOT NULL UNIQUE,
    original TEXT NOT NULL, intent TEXT, winner TEXT)'''


def journal(c,row):
    s=c.execute('SELECT * FROM recovery37 WHERE job_id=?',(row['id'],)).fetchone()
    need(s and row['status']=='recover37:'+stage_for(row['fighter']) and row['note']==s['token'], 'stale recovery ownership')
    a=json.loads(s['original'])
    need(a['job']==dict(json.loads(row['spec']),id=row['id']) and s['prior']==ORIGINAL[row['fighter']], 'changed board or recovery journal')
    return dict(s)


def reserve(root,f):
    with contextlib.closing(db(root,True)) as c, c:
        c.execute('BEGIN IMMEDIATE'); row=row_for(c,f)
        if row['status'].startswith('recover37:'):
            return json.loads(journal(c,row)['original'])
        a=inspect_original(root,f,row)
        need(a['action'] in ('terminal-guard; needs live gates','reconcile-same-id','collect-same-id'), 'not safely recoverable')
        d=root/f/'v001'; a['token']='recover37-'+str(uuid4()); a['note']=row['note']
        a['original_files']={p.name:sha(p) for p in d.iterdir() if p.is_file()}
        c.execute(TABLE)
        c.execute('INSERT INTO recovery37(job_id,prior,token,original) VALUES(?,?,?,?)',(row['id'],ORIGINAL[f],a['token'],json.dumps(a)))
        n=c.execute('UPDATE jobs SET status=?,note=? WHERE id=? AND status=? AND note=?',('recover37:'+a['stage'],a['token'],row['id'],'hold',row['note'])).rowcount
        need(n==1,'lost board claim'); return a


def state(root,a):
    with contextlib.closing(db(root)) as c:
        s=journal(c,row_for(c,a['fighter'])); need(a==json.loads(s['original']),'stale reservation'); return s


def successor(a):
    pid=str(uuid4()); digest=a['pins'].get('plate',a['pins']['guide'])
    return dict(prompt_id=pid, graph=recipe(a['job'],a['stage'],pid,digest), identity=a['receipt']['identity'], prior_prompt_id=ORIGINAL[a['fighter']], pins=a['pins'])


def validate_intent(a,r):
    pid=r['prompt_id']; digest=a['pins'].get('plate',a['pins']['guide'])
    need(str(UUID(pid))==pid and pid!=ORIGINAL[a['fighter']] and r['prior_prompt_id']==ORIGINAL[a['fighter']]
         and r['pins']==a['pins'] and r['identity']==a['receipt']['identity'] and r['graph']==recipe(a['job'],a['stage'],pid,digest),'invalid successor journal')


def claim_intent(root,a,r=None):
    need(a['fighter']!='katsuo' and a['action']=='terminal-guard; needs live gates','no successor for ambiguous timeout')
    r=successor(a) if r is None else r
    validate_intent(a,r)
    with contextlib.closing(db(root,True)) as c,c:
        c.execute('BEGIN IMMEDIATE'); s=journal(c,row_for(c,a['fighter']))
        need(json.loads(s['original'])==a,'changed reservation')
        if not c.execute('UPDATE recovery37 SET intent=? WHERE token=? AND intent IS NULL',(json.dumps(r),a['token'])).rowcount: return None
    return r  # Only this invocation, after COMMIT, has a one-use dispatch permit.


class Live:
    """Local, bounded HTTP. No retry/redirect machinery for POST, no global free/interrupt."""
    queue_tool=ref.LOCK.with_name('heavyq.py')
    clock=staticmethod(time.monotonic)
    sleep=staticmethod(time.sleep)
    ram=staticmethod(bake._available)

    def check(self,tag): need(load(ref.LOCK)['job']==tag,'heavy lease lost')

    def heavyq(self,*args):
        import subprocess
        subprocess.run([sys.executable,'-B',str(self.queue_tool),*args],env=dict(os.environ,HEAVYQ_MAX_AGE_MIN='inf'),check=True,timeout=1230 if args[0]=='acquire' else 10,stdout=sys.stderr)

    def acquire(self,tag):
        try:
            owner=load(ref.LOCK)['job']
        except FileNotFoundError:
            owner=None
        if owner!=tag:
            self.heavyq('acquire',tag,'--timeout-min','20')
        self.check(tag)

    def release(self,tag): self.check(tag); self.heavyq('release',tag)

    def resources(self,d):
        import psutil
        heavy={'blender.exe','cargo.exe','rustc.exe','nvcc.exe'}
        return psutil.disk_usage(str(d)).free, any((p.info['name'] or '').lower() in heavy for p in psutil.process_iter(['name']))

    def http(self,port,path,data=None,kind='application/json',timeout=3):
        from http.client import HTTPConnection
        with contextlib.closing(HTTPConnection('127.0.0.1',port,timeout=timeout)) as conn:
            conn.request('GET' if data is None else 'POST','/'+path,body=data,headers={'Content-Type':kind})
            res=conn.getresponse()
            if res.status!=200: raise OSError(f'{port}/{path}: HTTP {res.status}')
            return res.read()

    def api(self,port,path,obj=None):
        return json.loads(self.http(port,path,None if obj is None else json.dumps(obj).encode()) or b'{}')

    def queues(self):
        out={}
        for port in (8188,8189):
            q=self.api(port,'queue'); out[port]=[]
            for k in ('running','pending'):
                rows=q['queue_'+k]; need(isinstance(rows,list),'malformed queue')
                out[port].extend((k,row[1],row[2]) for row in rows)
        return out

    def hist(self,port,pid): return self.api(port,'history/'+pid).get(pid)

    def view(self,port,record):
        from urllib.parse import urlencode
        return self.http(port,'view?'+urlencode({k:record[k] for k in ('filename','type','subfolder')}),timeout=15)

    def verify_input(self,port,name,raw):
        need(self.view(port,dict(filename=name,type='input',subfolder=''))==raw,'uploaded input mismatch')

    def upload(self,port,name,raw):
        # Existing local worker helpers upload a unique name and read back exact bytes.
        if port==8189: bake._upload(name,raw)
        else: ref._upload(raw,name)

    def no_partial(self,port,rec):
        if port==8189:
            prefix=Path('C:/AI/comfy-3d/app/output')/rec['graph']['20']['inputs']['filename_prefix']
            need(prefix.parent.is_dir() and not any(p.name.startswith(prefix.name) for p in prefix.parent.iterdir()),'previous shape output exists or output root unavailable')

    def submit(self,port,r):
        pid=r['prompt_id']; reply=self.api(port,'prompt',dict(prompt=r['graph'],prompt_id=pid,client_id=pid))
        need(reply.get('prompt_id')==pid,'ambiguous POST response; reconcile only')

    def cancel(self,port,kind,pid):
        if kind=='running': self.api(port,'interrupt',{'prompt_id':pid})
        else: self.api(port,'queue',{'delete':[pid]})


@contextlib.contextmanager
def runner(work):
    # Windows releases the byte lock on process death; never delete the lock file.
    import msvcrt
    work.mkdir(exist_ok=True,parents=True)
    with (work/'runner.lock').open('a+b') as f:
        f.seek(0); msvcrt.locking(f.fileno(),msvcrt.LK_NBLCK,1)
        try: yield
        finally: f.seek(0); msvcrt.locking(f.fileno(),msvcrt.LK_UNLCK,1)


def same_inputs(d,a):
    identity,p=pins(d,a['job'],a['stage'])
    need(p==a['pins'] and identity==a['receipt']['identity'],'pinned inputs changed')
    key='plate' if a['stage']=='shape' else 'guide'; raw=(d/(key+'.png')).read_bytes()
    need(bake._sha(raw)==p[key],'input changed while reading pinned bytes'); return raw


def verify_prior(d,a):
    need({p.name for p in d.iterdir() if p.name!='recover37'}==set(a['original_files']), 'unexpected or missing original artifact')
    for name,digest in a['original_files'].items(): need(sha(d/name)==digest,'prior evidence changed: '+name)
    return same_inputs(d,a)


def input_name(rec,port): return rec['graph']['1' if port==8189 else '2']['inputs']['image']


def fresh(op,a,d,port):
    need(not (d.parents[1]/'STOP').exists(),'line stopped: no fresh dispatch')
    op.check(a['token'])
    need(op.hist(port,ORIGINAL[a['fighter']])==a['history'] and a['history'] is not None,'original terminal history unavailable or changed')
    op.no_partial(port,a['receipt'])
    q=op.queues(); need(not q[8188] and not q[8189],'queues not idle'); disk,busy=op.resources(d); ram=op.ram()
    need(disk>=36*GIB and not busy and ram>=ram_floor(12*GIB),'unsafe RAM, disk or competing heavy process'); return ram


def cooldown(op,a,d,port):
    # Start the full quiet window on *this* observation (never infer pressure age
    # from an old mtime). Abort rather than restart the timer on a bad sample.
    fresh(op,a,d,port); end=op.clock()+60
    if not ram_floor(12*GIB): return
    while op.clock()<end:
        op.sleep(min(.5,end-op.clock())); need(op.ram()>=12*GIB,'RAM pressure in cooldown')


def stable_samples(op,a,d,port):
    samples=[]
    # Allow up to two minutes for a complete nondeclining window.
    # fresh still aborts immediately on any resource or ownership failure.
    for n in range(25):
        if n: op.sleep(5)
        samples.append(fresh(op,a,d,port))
        if not ram_floor(12*GIB): return samples
        need(samples[-1]>=12*GIB,'RAM samples below margin')
        window=samples[-3:]
        if len(window)==3 and window==sorted(window): return window
    raise ValueError('RAM samples declining; no stable window')


class Watch:
    """RAM sampling does not share a thread with history, queue, or submission I/O."""
    def __init__(self,op,port,w,pid,armed):
        import threading
        self.op=op; self.w=w; self.pid=pid; self.stop=threading.Event(); self.error=None
        self.armed=armed; self.lock=threading.Lock()
        self.floor=(86*GIB//10+1) if port==8188 else 7*GIB//2
        self.minimum=None; self.at=None; self.pre=None; self.latched=(w/'guard.json').exists()
        self.thread=threading.Thread(target=self.loop,name='recover37-RAM',daemon=True)

    def sample(self):
        with self.lock: self._sample()

    def _sample(self):
        n=self.op.ram(); t=time.time()
        if self.pre is None: self.pre=n
        if self.minimum is None or n<self.minimum: self.minimum,self.at=n,t
        if self.armed and n<ram_floor(self.floor) and not self.latched:
            bake._save(self.w/'guard.json',dict(prompt_id=self.pid,bytes=n,floor=self.floor,at=t)); self.latched=True

    def loop(self):
        try:
            while not self.stop.wait(.25): self.sample()
        except Exception as e: self.error=e

    def __enter__(self): self.sample(); self.thread.start(); return self
    def __exit__(self,*unused):
        self.stop.set(); self.thread.join(); bake._save(self.w/'ram.json',dict(prompt_id=self.pid,preflight=self.pre,minimum=self.minimum,at=self.at,floor=self.floor))


def matches(q,port,rec):
    hits=[(p,k,g) for p,rows in q.items() for k,pid,g in rows if pid==rec['prompt_id']]
    need(not hits or (len(hits)==1 and hits[0][0]==port and hits[0][2]==rec['graph']), 'duplicate UUID or conflicting queue graph')
    return hits


def reconcile(op,a,port,r,w,watch,timeout,raw):
    deadline=op.clock()+timeout; delay=.25; pid=r['prompt_id']
    while op.clock()<deadline:
        op.check(a['token']); start=op.clock()
        if watch.error: raise watch.error
        try:
            q=op.queues(); mid=op.clock(); hits=matches(q,port,r)
            if hits:
                watch.armed=True; watch.sample()
            try: h=op.hist(port,pid)
            except OSError: h=None  # A stuck history endpoint must not starve the owned-ID guard.
            saved=w/'terminal.json'
            if saved.exists():
                old=load(saved); need(h is None or h==old,'saved/live terminal history conflict'); h=old
            if h is not None:
                need(not hits,'terminal history conflicts with active UUID'); verdict(r,h,watch.latched)
                bake._save(w/'poll.json',dict(prompt_id=pid,stage=a['stage'],queue_seconds=mid-start,history_seconds=op.clock()-mid,status=h['status']['status_str']))
                return h
            if watch.latched and hits and sum(map(len,q.values()))==1 and not (w/'cancel-intent.json').exists():
                # Recheck on both ports immediately before the ID-scoped request.
                op.verify_input(port,input_name(r,port),raw)
                q=op.queues(); hits=matches(q,port,r)
                if hits and sum(map(len,q.values()))==1:
                    op.check(a['token']); bake._save(w/'cancel-intent.json',dict(pid=pid,kind=hits[0][1])); op.cancel(port,hits[0][1],pid)
            delay=.35 if hits else min(2,delay*2)
        except (TimeoutError,OSError): delay=min(2,delay*2)  # GETs only; cancellation intent is never replayed.
        op.sleep(delay)
    return None


def stage_winner(op,a,port,r,h,w,d):
    raw=same_inputs(d,a); op.verify_input(port,input_name(r,port),raw); stage=a['stage']
    receipt=dict(r); outputs=h['outputs']; files={}
    if stage=='shape':
        for event,detail in h['status']['messages']:
            if event=='execution_cached': need(not set(detail['nodes']).intersection({'4','5','6'}),'cached geometry')
        record,=outputs['20']['files']; bake._record_ok(record,r['graph']['20']['inputs']['filename_prefix'],'glb')
        model=op.view(port,record); bake._verify_glb(model,'shape'); files['shape.glb']=model
        receipt['files']={'shape.glb':bake._sha(model)}
        files['shape-graph.json']=json.dumps(r['graph'],indent=2).encode()
    else:
        record,=outputs['8']['images']; name=record['filename']
        need(record['type']=='temp' and record['subfolder']=='' and Path(name).name==name and name.endswith('.png'),'unexpected preview')
        image=op.view(port,record); ref._validate_output(image,raw); files['reference.png']=image
        receipt['output_sha256']=bake._sha(image)
        files['source.json']=json.dumps(dict(path=str((d/'reference.png').resolve()),sha256=receipt['output_sha256'])).encode()
    files[stage+'-history.json']=json.dumps(h,indent=2).encode(); files[stage+'-receipt.json']=json.dumps(receipt,indent=2).encode()
    for k,v in files.items(): bake._atomic(w/k,v)
    return dict(pid=r['prompt_id'],files={k:bake._sha(v) for k,v in files.items()})


def finish(root,a,status,note):
    with contextlib.closing(db(root,True)) as c,c:
        c.execute('BEGIN IMMEDIATE'); journal(c,row_for(c,a['fighter']))
        need(c.execute('UPDATE jobs SET status=?,note=? WHERE id=? AND status=? AND note=?',(status,note,a['job']['id'],'recover37:'+a['stage'],a['token'])).rowcount==1,'lost finish CAS')


def promote(root,a,d,work,winner):
    # Journaled hashes make this restartable after *any* individual file replace.
    w=work/winner['pid']; originals=a['original_files']; files=winner['files']; stage=a['stage']
    expected={stage+'-history.json',stage+'-receipt.json'} | ({'shape.glb','shape-graph.json'} if stage=='shape' else {'reference.png','source.json'})
    need(set(files)==expected,'invalid winner manifest'); next_stage='paint' if stage=='shape' else 'matte'
    with contextlib.closing(db(root,True)) as c,c:
        c.execute('BEGIN IMMEDIATE'); s=journal(c,row_for(c,a['fighter']))
        current=json.loads(s['intent']) if s['intent'] else a['receipt']
        need(winner==json.loads(s['winner']) and current['prompt_id']==winner['pid'],'winner ownership mismatch')
        same_inputs(d,a)
        need(all(p.name in originals or p.name in files or p.name=='recover37' for p in d.iterdir()),'untracked output during promotion')
        for k,digest in originals.items():
            need(sha(work/'prior'/k)==digest,'prior archive changed: '+k)
            if k not in files: need(sha(d/k)==digest,'prior evidence changed: '+k)
        for k,digest in files.items():
            need(sha(w/k)==digest,'staged winner changed: '+k)
            if (d/k).exists() and sha(d/k)==digest: continue
            need(not (d/k).exists() if k not in originals else sha(d/k)==originals[k], 'canonical artifact conflict: '+k)
            bake._atomic(d/k,(w/k).read_bytes())
        need(all(sha(d/k)==digest for k,digest in files.items()),'winner readback failed'); same_inputs(d,a)
        need(c.execute('UPDATE jobs SET status=?,note=? WHERE id=? AND status=? AND note=?',(next_stage,'',a['job']['id'],'recover37:'+stage,a['token'])).rowcount==1,'lost promotion CAS')
    return dict(action=next_stage,prompt_id=winner['pid'])


def apply(root,f,op=None,*,timeout=900):
    need(f in ORIGINAL,'out of scope'); op=Live() if op is None else op
    a=reserve(root,f); d=root/f/'v001'; work=d/'recover37'/a['token']; port=8189 if a['stage']=='shape' else 8188
    with runner(work):
        s=state(root,a); op.acquire(a['token']); release=False
        try:
            if s['winner']:
                op.release(a['token']); return promote(root,a,d,work,json.loads(s['winner']))
            r=json.loads(s['intent']) if s['intent'] else a['receipt']; new=False
            if s['intent']: validate_intent(a,r)
            release=not s['intent'] and a['action']=='terminal-guard; needs live gates'
            raw=verify_prior(d,a); prior=work/'prior'; prior.mkdir(exist_ok=True)
            for k,digest in a['original_files'].items():
                if not (prior/k).exists(): bake._atomic(prior/k,(d/k).read_bytes())
                need(sha(prior/k)==digest,'original archive mismatch')
            if release:
                cooldown(op,a,d,port); r=successor(a); name=input_name(r,port)
                op.verify_input(port,input_name(a['receipt'],port),raw); op.upload(port,name,raw); op.verify_input(port,name,raw)
                samples=stable_samples(op,a,d,port); need(verify_prior(d,a)==raw,'input changed after upload'); new=True
            pid=r['prompt_id']; w=work/pid; w.mkdir(exist_ok=True)
            if new:
                bake._save(w/'preflight.json',dict(samples=samples,stage=a['stage'],process=os.getpid(),at=time.time()))
                bake._save(w/'intent.json',r); need(claim_intent(root,a,r) is not None,'lost dispatch permit')
            with Watch(op,port,w,pid,new) as watch:
                if new:
                    # Final admission *after* the FULL-synchronous commit. A crash
                    # or gate failure here consumes the intent without sending it.
                    need(verify_prior(d,a)==raw,'input pin drift'); op.verify_input(port,input_name(r,port),raw)
                    state(root,a); need(op.hist(port,pid) is None,'successor UUID already present'); fresh(op,a,d,port)
                    op.check(a['token']); need(not watch.error and not watch.latched and op.ram()>=ram_floor(12*GIB),'pressure before POST')
                    release=False
                    try: op.submit(port,r)
                    except (OSError,ValueError) as exc: bake._save(w/'ambiguous-post.json',dict(error=str(exc),pid=pid))
                h=reconcile(op,a,port,r,w,watch,timeout,raw)
            if watch.error: raise watch.error
            if h is None:
                result=dict(action='operator-reconciliation',prompt_id=pid,reason='bounded wait expired; heavy lease retained, no replay')
                bake._save(w/'decision.json',result); return result
            release=True; bake._save(w/'terminal.json',h)
            action=verdict(r,h,watch.latched or (w/'guard.json').exists()); bake._save(w/'decision.json',dict(action=action,prompt_id=pid))
            if action!='collect-same-id':
                op.release(a['token']); release=False; finish(root,a,'hold','recover37: terminal failure; inspect '+pid)
                return dict(action='hold',prompt_id=pid)
            need(op.ram()>=ram_floor(10*GIB),'defer validated-success collection: low RAM')
            disk,busy=op.resources(d); need(disk>=36*GIB and not busy,'defer collection: resource reserve')
            winner=stage_winner(op,a,port,r,h,w,d); verify_prior(d,a)
            with contextlib.closing(db(root,True)) as c,c:
                c.execute('BEGIN IMMEDIATE'); journal(c,row_for(c,f)); need(c.execute('UPDATE recovery37 SET winner=? WHERE token=? AND winner IS NULL',(json.dumps(winner),a['token'])).rowcount==1,'winner CAS conflict')
            op.release(a['token']); release=False; return promote(root,a,d,work,winner)
        finally:
            if release: op.release(a['token'])  # Unknown/in-flight POSTs retain quarantine across process exit.


def main(argv=None):
    ap=argparse.ArgumentParser(description=__doc__,allow_abbrev=False)
    mode=ap.add_mutually_exclusive_group(); mode.add_argument('--dry-run',action='store_true'); mode.add_argument('--apply',action='append',choices=ORIGINAL,metavar='FIGHTER')
    args=ap.parse_args(argv)
    if args.apply:
        if len(args.apply)!=1: ap.error('apply exactly one fighter per invocation')
        result=apply(ROOT,args.apply[0]); print(json.dumps(result,indent=2)); return 0 if result['action'] in ('paint','matte') else 1
    results=[]
    for f in ORIGINAL:
        try: results.append(audit(ROOT,f))
        except (OSError,ValueError,KeyError,TypeError,IndexError,sqlite3.Error) as e: results.append(dict(fighter=f,action='hold',reason=str(e)))
    print(json.dumps(results,indent=2))


if __name__=='__main__': sys.exit(main())
