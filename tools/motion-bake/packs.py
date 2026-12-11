from pathlib import Path,PurePosixPath
from zipfile import ZipFile
import types,importlib,json,hashlib,sys,re,concurrent.futures,subprocess,struct
w=Path('work/mixamo-native');p=w/'private';dl=Path('C:/Users/akodo/Downloads')
sys.path.insert(0,str(w.resolve()))
pkg=types.ModuleType('private_fbx');pkg.__path__=['work/yosai-cervical/blender-runtime/5.3/scripts/addons_core/io_scene_fbx'];sys.modules[pkg.__name__]=pkg
reader=importlib.import_module('private_fbx.parse_fbx')
def slug(s):return re.sub(r'[^a-z0-9]+','-',s.lower()).strip('-')
def curve_id(path):
 root=reader.parse(str(path))[0];objects=next(c for c in root.elems if c.id==b'Objects').elems;connections=next(c for c in root.elems if c.id==b'Connections').elems
 connected={c.props[1]:(c.props[2],c.props[3])for c in connections if len(c.props)>3 and c.props[0]==b'OP'}
 byid={o.props[0]:o for o in objects if o.props}
 def name(i):return byid[i].props[1].split(b'\0')[0]
 records=[]
 for o in objects:
  if o.id!=b'AnimationCurve' or o.props[0] not in connected:continue
  node,axis=connected[o.props[0]]
  if node not in connected:continue
  target,prop=connected[node];h=hashlib.sha256()
  for e in o.elems:
   if e.id in (b'KeyTime',b'KeyValueFloat',b'KeyAttrFlags',b'KeyAttrDataFloat',b'KeyAttrRefCount'):h.update(e.id+e.props[0].tobytes())
  records.append((name(target),prop,axis,h.digest()))
 # Include source bind transforms; equal curves on differently proportioned characters need their own fits.
 bind=[]
 for o in objects:
  if o.id!=b'Model':continue
  p70=next((c for c in o.elems if c.id==b'Properties70'),None)
  if p70:bind.extend([(name(o.props[0]),v.props[0],str(v.props[4:]).encode())for v in p70.elems if v.props[0] in (b'Lcl Translation',b'Lcl Rotation',b'Lcl Scaling',b'PreRotation',b'PostRotation')])
 return hashlib.sha256(b''.join(b'|'.join(row) for row in sorted(records)+sorted(bind))).hexdigest()
canon={};members=[];tasks=[];seen=set()
for f in [dl/'Defeated.fbx',*sorted(dl.glob('*.fbx'))]:
 if f in seen or f.name in ('X Bot.fbx','Defeated(1).fbx'):continue
 seen.add(f);k=slug(f.stem)
 try:sig=curve_id(f)
 except (OSError,ValueError,IndexError,EOFError):continue
 canon.setdefault(sig,k)
 if not (p/k/'gendo.json').is_file():tasks.append((f,k,f.stem))
for zpath in sorted((f for f in dl.glob('*.zip') if re.search(r'pack(?:\s*\(\d+\))?$',f.stem,re.I)),key=lambda f:(re.sub(r'\(\d+\)$','',f.stem),bool(re.search(r'\(\d+\)$',f.stem)),f.stem)):
 pack=slug(re.sub(r'\s+pack(?=\s*(?:\(\d+\))?$)','',zpath.stem,flags=re.I))
 with ZipFile(zpath)as z:
  for member in z.infolist():
   if not member.filename.lower().endswith('.fbx'):continue
   path=PurePosixPath(member.filename.replace('\\','/'))
   if path.is_absolute() or '..' in path.parts or member.file_size>100_000_000:raise ValueError('Unsafe member '+member.filename)
   name=path.stem;key=pack+'--'+slug(name);entry=dict(pack=zpath.stem,archive=zpath.name,member=member.filename,slug=key)
   if name.casefold().replace(' ','') in ['xbot','ybot']:entry['reference']=True;members.append(entry);continue
   raw=z.read(member);dest=p/'source-fbx'/pack/(slug(name)+'.fbx');dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(raw)
   sig=curve_id(dest);entry['curveSha256']=sig;entry['fbxSha256']=hashlib.sha256(raw).hexdigest();entry['canonical']=canon.setdefault(sig,key);members.append(entry)
   if entry['canonical']==key:tasks.append((dest,key,name))
index=p/'pack-index.json';index.write_text(json.dumps({'members':members},indent=2));print('members',len(members),'canonical jobs',len(tasks),flush=True)
def extract(v):
 f,key,title=v;dst=p/(key+'-source.json')
 if dst.exists():return
 subprocess.run(['work/yosai-cervical/blender-runtime/blender.exe','-b','-t','1','-noaudio','--python-exit-code','7','-P',str(Path(__file__).resolve().with_name('extract.py')),'--',str(f),str(dst)],stdout=subprocess.DEVNULL,check=True)
tasks.sort(key=lambda t: 0 if not t[1].startswith('great-sword') else 1)
with concurrent.futures.ThreadPoolExecutor(2)as pool:list(pool.map(extract,tasks))
print('extracted',len(tasks),flush=True)
