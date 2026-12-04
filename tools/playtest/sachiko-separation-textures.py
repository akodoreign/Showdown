"""Extract installed Sachiko GLB base-color images for the socketless replay.
Usage: py -3.11 tools/playtest/sachiko-separation-textures.py <external-directory>
Pillow decodes the same encoded image bytes seen by GLTFLoader. No source edits.
"""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from struct import pack, unpack_from
import sys
from PIL import Image

repo = Path(__file__).resolve().parents[2]
out = Path(sys.argv[1]).resolve()
if out.is_relative_to(repo):
    raise SystemExit('Write decoded QA textures outside the checkout')
out.mkdir(parents=True, exist_ok=True)
base = repo / 'art/True3d'
files = [base/'sachiko/sachiko_base.glb', base/'sachiko/weapons/sachiko_tetsubo.glb', *sorted((base/'wardrobe/sachiko').glob('*.glb'))]
for file in files:
    data = file.read_bytes()
    length, = unpack_from('<I', data, 12)
    gltf = json.loads(data[20:20+length])
    blob = memoryview(data)[28+length:]
    for image in gltf.get('images', []):
        view = gltf['bufferViews'][image['bufferView']]
        start = view.get('byteOffset', 0)
        encoded = blob[start:start+view['byteLength']]
        path = out/(sha256(encoded).hexdigest()+'.rgb')
        if path.exists():
            continue
        with Image.open(BytesIO(encoded)) as im:
            rgb = im.convert('RGB')
            path.write_bytes(pack('<II', *rgb.size)+rgb.tobytes())
    print(file.name,sha256(data).hexdigest())
