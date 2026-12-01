"""Verify exported fighter skins against the game's original rigs and diffuse atlases."""
import hashlib
import io
import json
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image

from build_combat_bodies import ART, FIGURES, LONG


class Model:
    def __init__(self,path):
        blob=path.read_bytes()
        magic,version,length=struct.unpack_from("<4sII",blob)
        if (magic,version,length)!=(b"glTF",2,len(blob)):raise ValueError(path)
        n=struct.unpack_from("<I",blob,12)[0]
        self.doc=json.loads(blob[20:20+n]);self.data=memoryview(blob)[28+n:]
        self.sha=hashlib.sha256(blob).hexdigest()

    def view(self,i):
        v=self.doc["bufferViews"][i];start=v.get("byteOffset",0)
        return self.data[start:start+v["byteLength"]]

    def acc(self,i):
        a=self.doc["accessors"][i];dims={"VEC2":2,"VEC3":3,"VEC4":4,"SCALAR":1,"MAT4":16}[a["type"]]
        dt={5126:"<f4",5125:"<u4",5123:"<u2",5121:"u1"}[a["componentType"]]
        return np.frombuffer(self.view(a["bufferView"]),dt,a["count"]*dims,a.get("byteOffset",0)).reshape(-1,dims)

    def image(self,i):
        return Image.open(io.BytesIO(self.view(self.doc["images"][i]["bufferView"]))).size


def verify(key):
    base=ART/key
    src=Model(base/f"{key}_base.glb"); body=Model(base/"combat-body.glb"); d=body.doc; r=FIGURES[key]
    sizes={im["name"]:body.image(i) for i,im in enumerate(d["images"])}
    assert sizes["original"]==src.image(0),(key,sizes)
    if key in LONG:
        donor=LONG[key][0]
        assert sizes["core"]==Model(ART/donor/(donor+"_base.glb")).image(0)
    sk=d["skins"][0]
    names=[d["nodes"][i]["name"] for i in sk["joints"]]
    inv=body.acc(sk["inverseBindMatrices"]).reshape(-1,4,4).transpose(0,2,1)
    parent={c:i for i,n in enumerate(d["nodes"]) for c in n.get("children",[])}
    world={}
    for i,name in zip(sk["joints"],names):
        xyz=np.array(d["nodes"][i]["translation"])+world.get(parent.get(i),0)
        world[i]=xyz
        assert np.allclose(xyz,r["joints"][name],atol=2e-6),(key,name)
        assert np.allclose(inv[names.index(name),:3,3],-xyz,atol=2e-6)
    low,high=1e9,-1e9
    for mesh in d["meshes"]:
        for prim in mesh["primitives"]:
            a=prim["attributes"];p=body.acc(a["POSITION"]);w=body.acc(a["WEIGHTS_0"]);ix=body.acc(a["JOINTS_0"])
            assert np.isfinite(p).all() and np.isfinite(w).all() and (w>=0).all() and np.allclose(w.sum(axis=1),1,atol=.00001)
            assert ix.max()<len(names) and body.acc(prim["indices"]).max()<len(p)
            low=min(low,p[:,1].min());high=max(high,p[:,1].max())
            if mesh["name"] in ("combat_hair","combat_veil"):
                allowed=np.isin(ix,[names.index(n) for n in ("head","neck","chest","spine")])
                assert not np.any((~allowed)&(w>.00001)),key+" hair attached to a limb"
    assert abs(low)<.001 and abs(high-r["height"])<.001,(key,low,high)
    return {"body_sha256":body.sha,"source_sha256":src.sha,"rest_height_m":float(high-low),"images":sizes}


if __name__=="__main__":
    print(json.dumps({key:verify(key) for key in sys.argv[1:] or FIGURES},indent=2))
