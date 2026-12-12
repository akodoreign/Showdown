"""CPU contract tests. Run: py -3.11 -B -m unittest -v test_skin_worker"""
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
import io
import struct

import numpy as np
from PIL import Image, ImageDraw
from qa_assets.glb import Asset
from qa_assets.cpu_preview import sheet, BACKGROUND

PILOT = Path.home() / 'Documents/Showdown-Fighter-Rebuild/Production/rensei/v001'
SCRATCH = Path.home() / 'AppData/Local/hermes/cache/scratch'


def inspect(path):
    a = Asset(path.read_bytes())
    r = dict(triangles=0, surface_triangles=0, issues=[], primitives=[])
    packets, bounds = a.inspect(r)
    board, views = sheet(packets, bounds, 400)
    return a, np.asarray(board), r, views


class Pilot(unittest.TestCase):
    @unittest.skipUnless((PILOT/'paint.glb').is_file(), 'Rensei production fixture unavailable')
    def test_new_glb_preserves_mesh_face_and_improves_visible_kit_and_hands(self):
        from importlib.util import find_spec
        self.assertIsNotNone(find_spec('skin_worker'), 'skin_worker.correct not implemented')
        from skin_worker import correct
        src = PILOT/'paint.glb'
        job = json.loads((PILOT/'job.json').read_text())
        before_hash = hashlib.sha256(src.read_bytes()).digest()
        with tempfile.TemporaryDirectory(dir=SCRATCH) as tmp:
            dst = Path(tmp)/'new.glb'
            self.assertEqual(correct(job, src, dst), dst)
            a, old, old_r, old_v = inspect(src)
            b, new, new_r, new_v = inspect(dst)
            self.assertEqual(old_r, new_r)
            self.assertEqual(old_v, new_v)
            for k in a.doc.keys()-{'images','buffers','bufferViews'}:
                self.assertEqual(a.doc[k], b.doc[k], k)
            for i in {v['bufferView'] for v in a.doc['accessors']}:
                self.assertEqual(bytes(a.view(i)[0]), bytes(b.view(i)[0]))
            np.testing.assert_array_equal(old[68:121,170:231], new[68:121,170:231])
            neck = np.zeros(old.shape[:2],bool); neck[115:125,1391:1409] = True
            neck &= old[:,:,2].astype('i2')>old[:,:,0].astype('i2')+15
            self.assertGreater(neck.sum(),50)
            self.assertLess(np.max(new[neck,1].astype(int)-old[neck,1]),20)
            skin = np.zeros(old.shape[:2], bool)
            skin[231:274,1200+94:1200+132] = True
            skin[231:274,1200+270:1200+305] = True
            skin &= (old != BACKGROUND).any(2)
            self.assertGreater(skin.sum(), 80)
            self.assertGreater(np.median(new[skin,1]), np.median(old[skin,1])+45)
            # Median alone hid untouched dark streaks on the distal fingers.
            self.assertLess(np.mean(new[skin,1]<75), .012)
            # Original exposed-color flecks within the quarter-view lower legs.
            kit = np.zeros_like(skin); kit[278:402,400+147:400+239] = True
            kit &= (old != BACKGROUND).any(2)
            def nonindigo(rgb):
                r,g,b = rgb.astype('i2').T
                return (b-r<8) | (b-g<5)
            self.assertGreater(nonindigo(old[kit]).sum(), 12)
            self.assertLess(nonindigo(new[kit]).sum(), nonindigo(old[kit]).sum()*.45)
            self.assertEqual(hashlib.sha256(src.read_bytes()).digest(), before_hash)
            with self.assertRaises(FileExistsError): correct(job,src,dst)
            with self.assertRaises((ValueError,FileExistsError)): correct(job,src,src)


class Contract(unittest.TestCase):
    def setUp(self):
        SCRATCH.mkdir(parents=True,exist_ok=True)
        tmp=tempfile.TemporaryDirectory(dir=SCRATCH); self.addCleanup(tmp.cleanup)
        self.d=Path(tmp.name); self.src=self.d/'input.glb'; self.dst=self.d/'new.glb'
        # Small independent fixture. The visible rectangle includes a denim
        # field with a contrasting stripe, and a genuine third-party detail.
        rgb=np.empty((96,96,3),'B'); rgb[:]=[34,40,81]; rgb[:,46:48]=[119,76,41]
        self.rgb=rgb; tex=io.BytesIO(); Image.fromarray(rgb).save(tex,'PNG')
        p=np.array([[x,y,.1] for y in np.linspace(0,1,11) for x in [-.23,.23]]+[[0,.5,-.1]],'<f4')
        uv=np.array([[x,1-y] for y in np.linspace(0,1,11) for x in [0,1]]+[[.5,.5]],'<f4')
        faces=[[i,i+1,i+3,i,i+3,i+2] for i in range(0,20,2)]
        idx=np.array(sum(faces,[])+[0,1,22],'<u2'); payload=[p.tobytes(),uv.tobytes(),idx.tobytes(),tex.getvalue()]
        views=[]; blob=b''
        for data in payload:
            blob+=bytes(-len(blob)%4); views.append(dict(buffer=0,byteOffset=len(blob),byteLength=len(data))); blob+=data
        doc=dict(asset={'version':'2.0'},scene=0,scenes=[{'nodes':[0]}],nodes=[{'mesh':0}],
            meshes=[{'primitives':[{'attributes':{'POSITION':0,'TEXCOORD_0':1},'indices':2,'material':0}]}],
            images=[{'bufferView':3,'mimeType':'image/png'}],textures=[{'source':0}],
            materials=[{'pbrMetallicRoughness':{'baseColorTexture':{'index':0}}}],
            buffers=[{'byteLength':len(blob)}],bufferViews=views,
            accessors=[dict(bufferView=i,componentType=t,type=k,count=n) for i,t,k,n in [(0,5126,'VEC3',len(p)),(1,5126,'VEC2',len(uv)),(2,5123,'SCALAR',len(idx))]])
        self.doc=doc; self.blob=blob; self.write_source()
        im=Image.new('RGB',(832,1216),(152,152,152)); draw=ImageDraw.Draw(im)
        draw.rectangle((310,100,520,1130), fill=(43,49,85)); draw.rectangle((310,100,520,250),fill=(224,185,149))
        for box in [(215,325,310,635),(520,325,615,635)]: draw.rectangle(box, fill=(224,185,149))
        im.save(self.d/'reference.png')

    def write_source(self):
        j=json.dumps(self.doc).encode(); j+=b' '*(-len(j)%4); b=self.blob+bytes(-len(self.blob)%4)
        self.src.write_bytes(struct.pack('<4sIII4s',b'glTF',2,28+len(b)+len(j),len(j),b'JSON')+j+struct.pack('<I4s',len(b),b'BIN\0')+b)

    def test_protect_overrides_cloth_and_explicit_skin_mask(self):
        from skin_worker import correct
        mask=np.zeros((96,96),'B');mask[:,:47]=255
        Image.fromarray(mask).save(self.d/'hold.png'); Image.new('L',(96,96),255).save(self.d/'allow.png')
        correct({'fighter':'fixture','skin_allow_mask':self.d/'allow.png','skin_protect_mask':self.d/'hold.png'},self.src,self.dst)
        got=Asset(self.dst.read_bytes()).image(0)[:,:,:3]
        np.testing.assert_array_equal(got[:,:47],self.rgb[:,:47]); self.assertGreater(np.sum(got[:,55:]!=self.rgb[:,55:]),100)

    def test_rejects_transparency_without_partial_output(self):
        from skin_worker import correct
        self.doc['materials'][0]['alphaMode']='MASK'; self.write_source()
        with self.assertRaisesRegex(ValueError,'opaque'): correct({},self.src,self.dst)
        self.assertFalse(self.dst.exists())

    def test_rejects_misaligned_protection(self):
        from skin_worker import correct
        Image.new('L',(32,32),255).save(self.d/'bad.png')
        with self.assertRaisesRegex(ValueError,'atlas-sized'):
            correct({'skin_protect_mask':self.d/'bad.png'},self.src,self.dst)
        self.assertFalse(self.dst.exists())


if __name__ == '__main__': unittest.main()
