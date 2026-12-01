"""Verify that the checked-in canonical inputs reproduce the staged Blender bodies.

blender -b -t 2 -P verify_combat_stage.py -- <true3d-stage> <output.json>
"""
import hashlib
import json
import struct
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils.kdtree import KDTree


stage, output = map(Path, sys.argv[sys.argv.index("--")+1:])
repo = Path(__file__).resolve().parents[2]
figures = json.loads((repo/"js"/"showdown-rig.json").read_text())["figures"]
rows = {}
for actor, rig in figures.items():
    work = stage/actor/"_work"
    blend = work/"prep.blend"
    bpy.ops.wm.open_mainfile(filepath=str(blend))
    obj = bpy.data.objects["body"]
    mesh = obj.data
    points = np.empty(len(mesh.vertices)*3, np.float32)
    mesh.vertices.foreach_get("co", points)
    matrix = np.array(obj.matrix_world)
    points = points.reshape(-1,3) @ matrix[:3,:3].T + matrix[:3,3]
    meta = json.loads((work/"views.json").read_text())
    points=points[:,[1,2,0]]/meta["scale"]
    mesh.calc_loop_triangles()
    faces=np.empty(len(mesh.loop_triangles)*3,np.int32)
    mesh.loop_triangles.foreach_get("vertices",faces)
    src=repo/"art"/"True3d"/actor/(actor+"_base.glb")
    raw=src.read_bytes(); n=struct.unpack_from("<I",raw,12)[0]
    gl=json.loads(raw[20:20+n]); data=memoryview(raw)[28+n:]
    prim=gl["meshes"][0]["primitives"][0]

    def acc(i, dtype, width):
        a=gl["accessors"][i]; v=gl["bufferViews"][a["bufferView"]]
        return np.frombuffer(data,dtype,a["count"]*width,v.get("byteOffset",0)+a.get("byteOffset",0)).reshape(-1,width)

    mx=np.array(gl["nodes"][-1]["matrix"]).reshape(4,4).T
    ref=acc(prim["attributes"]["POSITION"],"<f4",3) @ mx[:3,:3].T+mx[:3,3]
    tri=acc(prim["indices"],"<u4" if gl["accessors"][prim["indices"]]["componentType"]==5125 else "<u2",1).reshape(-1,3)
    spatial=KDTree(len(ref))
    for i, xyz in enumerate(ref): spatial.insert(xyz,i)
    spatial.balance()
    nearest=[spatial.find(q) for q in points]
    distance=max(row[2] for row in nearest)
    # glTF splits UV seams while the .blend may weld them. Compare position-indexed triangles.
    _, ids=np.unique(ref.astype("f"),axis=0,return_inverse=True)
    ids=ids.ravel()
    a=np.sort(ids[tri],axis=1)
    b=np.sort(ids[np.array([r[1] for r in nearest])[faces]].reshape(-1,3),axis=1)
    order=lambda t:t[np.lexsort(t.T)]
    if distance>2e-5 or a.shape!=b.shape or not np.array_equal(order(a),order(b)):
        raise ValueError(f"{actor}: staged/source topology differs ({distance} m)")
    rows[actor]={"scene":str(blend),"canonical_sha256":hashlib.sha256(raw).hexdigest(),
                 "triangles":len(a),"max_vertex_distance_m":distance,
                 "height_m":float(np.ptp(points[:,1]))}
    print("SOURCE MATCH",actor,distance,flush=True)
output.write_text(json.dumps(rows,indent=2))
