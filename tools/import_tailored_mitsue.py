"""Repack the three authored v41 Mitsue cuts without rewriting vertex/UV/material data."""
import copy
import hashlib
import json
import struct
from pathlib import Path

STAGES = ("intact", "torn", "shredded")
HASHES = ("ccd1fd39302468f40030a95f0f6b187e01eaab8e26b0db206210bef55b04fbf7",
          "c9667fbbe3d2b8f7f6b0766110b446675352b44005a39c625236a270074e72d9",
          "f2e716144caeb4a0ee660a3e724a6762d6331c9bf007cd9355eb2f5dab445c9b")
RECEIPTS = ("1a54a81aa2df5f54d7d6d3479feb0480a4350f038dad443c43fa21367be6bbe8",
            "5420ed1363936b1a5afad7980d1aa7e823b5f63dc567a86e615c49246fe3c322",
            "37af850722cc01ae043150563c5e715ca01352393562426e6b398a6e1977fcc1")
INSTALLED = "1f7cb3f4bc52fc5bd542951599ce9982e662f832efa3127cff03a55954b3f988"


def is_installed(path):
    return path.is_file() and hashlib.sha256(path.read_bytes()).hexdigest() == INSTALLED


def install(source, path):
    seen = {}; binary = bytearray()
    d = {"asset":{"version":"2.0","generator":"Showdown lossless garment-stage packer",
                  "extras":{"source":"mitsue-tailored-v41","sha256":HASHES}},
         "scene":0,"scenes":[{"nodes":[]}],"nodes":[],"meshes":[],"buffers":[{}],"accessors":[],"bufferViews":[]}
    for level, stage in enumerate(STAGES):
        blob=(source/(stage+".glb")).read_bytes()
        if hashlib.sha256(blob).hexdigest()!=HASHES[level]:
            raise ValueError(f"{stage} is not the measured v41 cut")
        n=struct.unpack_from("<I",blob,12)[0]
        doc=json.loads(blob[20:20+n]); buf=blob[28+n:]
        receipt=(source/(stage+".fit.json")).read_bytes()
        if hashlib.sha256(receipt).hexdigest()!=RECEIPTS[level]:
            raise ValueError(f"{stage} is not the measured v41 fit receipt")
        parts=json.loads(receipt)["parts"]
        def view(idx):
            v=doc["bufferViews"][idx].copy(); offset=v.pop("byteOffset",0)
            raw=buf[offset:offset+v["byteLength"]];key=(json.dumps(v,sort_keys=True),hashlib.sha256(raw).digest())
            if key not in seen:
                binary.extend(b"\0"*((-len(binary))%4));v["byteOffset"]=len(binary)
                seen[key]=len(d["bufferViews"]);d["bufferViews"].append(v);binary.extend(raw)
            return seen[key]
        def accessor(idx):
            a=doc["accessors"][idx].copy();a["bufferView"]=view(a["bufferView"])
            d["accessors"].append(a);return len(d["accessors"])-1
        if level==0:
            for key in ("materials","images","samplers","textures"):
                if key in doc:d[key]=copy.deepcopy(doc[key])
            for im in d["images"]:im["bufferView"]=view(im["bufferView"])
        for ni in doc["scenes"][doc.get("scene",0)]["nodes"]:
            node=doc["nodes"][ni].copy();name=node["name"];mesh=copy.deepcopy(doc["meshes"][node["mesh"]])
            primitive,=mesh["primitives"]
            count=doc["accessors"][primitive["indices"]]["count"]; primitive["indices"]=accessor(primitive["indices"])
            primitive["attributes"]={k:accessor(v) for k,v in primitive["attributes"].items()}
            node.update(name=stage+"_"+name,mesh=len(d["meshes"]),
                        extras={"cut":level,"fit":parts[name],"stageCounts":[count if i==level else 0 for i in range(3)]})
            d["scenes"][0]["nodes"].append(len(d["nodes"]));d["nodes"].append(node);d["meshes"].append(mesh)
    binary.extend(b"\0"*((-len(binary))%4));d["buffers"][0]["byteLength"]=len(binary)
    text=json.dumps(d,separators=(",",":")).encode();text+=b" "*((-len(text))%4)
    packed=(struct.pack("<4sIIII",b"glTF",2,28+len(text)+len(binary),len(text),0x4e4f534a)+text+
            struct.pack("<II",len(binary),0x004e4942)+binary)
    if hashlib.sha256(packed).hexdigest()!=INSTALLED:
        raise ValueError("Repacked garment differs from the verified v41 installation")
    path.write_bytes(packed)
