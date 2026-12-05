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
