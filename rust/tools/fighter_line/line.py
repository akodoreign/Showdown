import sqlite3,json,time,re,hashlib,os,threading,contextlib
from pathlib import Path
HOME=Path.home();ROOT=HOME/'Documents/Showdown-Fighter-Rebuild';REPO=HOME/'OneDrive/Documents/GitHub/Showdown';DOC=REPO/'rust/docs';DATA=ROOT/'Production';LOCK=threading.RLock()
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def atomic(p,s):
 tmp=p.with_suffix(p.suffix+'.line-tmp');tmp.write_text(s,encoding='utf8');os.replace(tmp,p)
def roster():
 rows=json.loads((ROOT/'whole-figure-briefs-01.json').read_text(encoding='utf8'));by={r['fighter']:r for r in rows};md=(DOC/'COMPLETION-0991.md').read_text(encoding='utf8');jobs=[]
 for num,name in re.findall(r'`#(\d+)` \*\*(\w+)\*\* — new model and materials',md):
  f=name.lower();r=by[f];b=REPO/'assets/busts'/f/'neutral.png';assert sha(r['reference'])==r['art_sha256'];jobs.append(dict(fighter=f,item=int(num),reference=r['reference'],art_sha256=r['art_sha256'],bust=str(b),bust_sha256=sha(b),seed=720196+int(num)*100,version=1))
 assert len(jobs)==len(by)==15 and {j['fighter'] for j in jobs}==set(by);return jobs
class Line:
 def __init__(self,root=DATA,ledger=DOC/'REVIEW-SCORE-0991.json'):
  self.root=root;root.mkdir(parents=True,exist_ok=True);self.ledger=ledger
  with self.db() as c:c.execute('CREATE TABLE IF NOT EXISTS jobs(id INTEGER PRIMARY KEY,fighter TEXT,version INTEGER,spec TEXT,status TEXT,note TEXT DEFAULT \'\',model TEXT,image TEXT,digest TEXT,picture TEXT,deadline REAL,decision REAL,UNIQUE(fighter,version))')
 @contextlib.contextmanager
 def db(self):
  with contextlib.closing(sqlite3.connect(self.root/'queue.sqlite',timeout=20)) as c:
   c.row_factory=sqlite3.Row
   with c:c.execute('BEGIN IMMEDIATE');yield c
 def seed(self,jobs):
  with self.db() as c:
   for j in jobs:c.execute('INSERT OR IGNORE INTO jobs(fighter,version,spec,status) VALUES(?,?,?,?)',(j['fighter'],j['version'],json.dumps(j),j.get('initial','prepare')))
 def claim(self,stage):
  with self.db() as c:
   r=c.execute('SELECT * FROM jobs WHERE status=? ORDER BY id LIMIT 1',(stage,)).fetchone()
   if r:
    c.execute('UPDATE jobs SET status=?,note=? WHERE id=?',('running:'+stage,'',r['id']));return dict(json.loads(r['spec']),id=r['id'])
 def finish(self,j,status,note=''):
  with self.db() as c:
   if c.execute("UPDATE jobs SET status=?,note=? WHERE id=? AND status LIKE 'running:%'",(status,note,j['id'])).rowcount!=1:raise ValueError('stale job')
 def folder(self,j):return self.root/j['fighter']/('v%03d'%j['version'])
 def publish(self,j,model,image,now=None):
  model,image=model.resolve(),image.resolve();assert all(p.is_relative_to(self.root.resolve()) and p.is_file() for p in [model,image]);h,k=sha(model),sha(image)
  with self.db() as c:
   if c.execute("UPDATE jobs SET status='review',model=?,image=?,digest=?,picture=?,deadline=? WHERE id=? AND status LIKE 'running:%'",(str(model),str(image),h,k,(time.time() if now is None else now)+3600,j['id'])).rowcount!=1:raise ValueError('stale job')
 def expire(self,c,t):c.execute("UPDATE jobs SET status='provisional' WHERE status='review' AND deadline<=?",(t,))
 def vote(self,i,choice,now=None):
  if choice not in ('great','remake'):raise ValueError('invalid vote')
  t=time.time() if now is None else now
  with LOCK:
   with self.db() as c:
    self.expire(c,t);r=c.execute('SELECT * FROM jobs WHERE id=?',(i,)).fetchone()
    if not r or r['status'] not in ('review','provisional') or (r['status']=='provisional' and choice!='remake'):raise ValueError('Review already closed')
    if sha(r['model'])!=r['digest'] or sha(r['image'])!=r['picture']:raise ValueError('Artifact changed')
    c.execute('UPDATE jobs SET status=?,decision=? WHERE id=?',(choice,t,i))
    if choice=='remake':
     j=json.loads(r['spec']);j.pop('initial',None);j['version']+=1;j['seed']+=1;c.execute("INSERT INTO jobs(fighter,version,spec,status) VALUES(?,?,?,'prepare')",(j['fighter'],j['version'],json.dumps(j)))
   self.sync()
 def sync(self):
  with LOCK,self.db() as c:
   ledger=json.loads(self.ledger.read_text(encoding='utf8'));events=ledger['events'];known={e.get('line_key') for e in events};dirty=False
   for r in c.execute("SELECT * FROM jobs WHERE status IN ('great','remake') ORDER BY decision"):
    key='%s:%s:%s'%(r['fighter'],r['version'],r['digest']);ok=r['status']=='great'
    if key not in known:
     events.append(dict(item=json.loads(r['spec'])['item'],version=f"{r['fighter'].title()} · base v{r['version']}",points=1 if ok else -1,verdict='looks great' if ok else 'remake',sha256=r['digest'],line_key=key,at=r['decision']));dirty=True
   if dirty:atomic(self.ledger,json.dumps(ledger,ensure_ascii=False,indent=2)+'\n')
   total=sum(e['points'] for e in events);md=self.ledger.parent/'COMPLETION-0991.md'
   if md.exists():
    txt=md.read_text(encoding='utf8');new=re.sub(r'\*\*Review score: [+-]?\d+\*\*',f'**Review score: {total:+}**',txt)
    if new!=txt:atomic(md,new)
   return total
 def state(self,now=None):
  now=time.time() if now is None else now
  with LOCK:
   score=self.sync()
   with self.db() as c:
    self.expire(c,now);rows=[dict(r) for r in c.execute('SELECT id,fighter,version,status,note,deadline,digest FROM jobs ORDER BY id')]
   return dict(score=score,now=now,cards=[r for r in rows if r['digest']],jobs=rows)
