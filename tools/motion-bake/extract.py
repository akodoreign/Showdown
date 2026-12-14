"""Run with Blender --background --factory-startup --python extract.py -- source.fbx extracted.json."""
import argparse, bisect, hashlib, json, math, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from mixamo_names import extraction_joints
import bpy
from mathutils import Vector, Matrix
parser=argparse.ArgumentParser()
parser.add_argument('source',type=Path);parser.add_argument('output',type=Path)
parser.add_argument('--aliases',type=Path);parser.add_argument('--action');parser.add_argument('--fps',type=float,default=60.)
args=parser.parse_args(sys.argv[sys.argv.index('--')+1:])
if not 1 <= args.fps <= 240:raise ValueError('Choose 1–240 samples/sec.')
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.fbx(filepath=str(args.source.resolve()),use_anim=True,anim_offset=0,automatic_bone_orientation=False,ignore_leaf_bones=False)
scene=bpy.context.scene
armatures=[o for o in scene.objects if o.type=='ARMATURE']
if len(armatures)!=1:raise ValueError(f'Expected one armature; found {[a.name for a in armatures]}')
arm=armatures[0];an=arm.animation_data
if not an:raise ValueError('This file contains no armature animation.')
actions=[a for a in bpy.data.actions if a.users and a.id_root in ('','OBJECT')] if bpy.app.version<(4,4) else list(bpy.data.actions)
if args.action:act=next((a for a in actions if a.name==args.action),None)
else:act=actions[0] if len(actions)==1 else None
if not act:raise ValueError('Select one action using --action from '+str([a.name for a in actions]))
an.action=act
if hasattr(act,'slots') and len(act.slots)==1:an.action_slot=act.slots[0]
alias=json.loads(args.aliases.read_text()) if args.aliases else {}
bones=extraction_joints(arm.data.bones, alias)
required=['Hips','Spine','Head','LeftArm','RightArm']+[s+n for s in ['Left','Right']for n in ['UpLeg','Leg','Foot','ToeBase']]
if not all(k in bones for k in required):raise ValueError('Missing Mixamo joints: '+str(sorted(set(required)-bones.keys())))
base=arm.matrix_world.copy()
rest={key:base@b.matrix_local for key,b in bones.items()}
x=(rest['LeftUpLeg'].translation-rest['RightUpLeg'].translation).normalized()
y=rest['Head'].translation-rest['Hips'].translation;y=(y-x*y.dot(x)).normalized()
z=x.cross(y).normalized()
if (rest['LeftToeBase'].translation-rest['LeftFoot'].translation).dot(z)<0:raise ValueError('Unsupported mirrored or inverted source coordinate frame.')
basis=Matrix([x,y,z]);C=basis.to_quaternion()
def p(v):return list(basis@v)
def quat(q):
 q.normalize();return [q.x,q.y,q.z,q.w]
rate=scene.render.fps/scene.render.fps_base
lo,hi=map(float,act.frame_range);duration=(hi-lo)/rate
if duration<=0:raise ValueError('Empty animation.')
steps=math.ceil(duration*args.fps-1.e-7);times=[i/args.fps for i in range(steps)]+[duration]
names=list(rest);frames=[]
for t in times:
 frame=lo+t*rate;scene.frame_set(math.floor(frame),subframe=frame%1)
 row=[]
 for k in names:
  b=bones[k];mat=arm.matrix_world@arm.pose.bones[b.name].matrix
  delta=C@mat.to_quaternion()@rest[k].to_quaternion().inverted()@C.inverted()
  row.extend(p(mat.translation)+quat(delta))
 frames.append([round(v,7)for v in row])
out={'sourceSha256':hashlib.sha256(args.source.read_bytes()).hexdigest(),'sourceName':args.source.name,'action':act.name,'nativeFPS':rate,'sourceFrames':[lo,hi],'times':times,'names':names,'rest':[p(rest[k].translation) for k in names],'frames':frames}
args.output.parent.mkdir(parents=True,exist_ok=True);args.output.write_text(json.dumps(out,separators=(',',':')))
