import unittest,tempfile
from flow import step,plate
from pathlib import Path
from line import Line,ROOT
class Flow(unittest.TestCase):
 def test_failure_moves_on(self):
  with tempfile.TemporaryDirectory() as d:
   l=Line(Path(d),Path(d)/'score');l.seed([dict(fighter=f,version=1,item=i,seed=i) for i,f in enumerate(['one','two'])]);seen=[]
   def work(s,j,p):
    seen.append(j['fighter'])
    if len(seen)==1:raise ValueError('bad input')
    return 'reference'
   for _ in range(2):self.assertTrue(step(l,['prepare'],work))
   self.assertEqual(seen,['one','two']);self.assertIsNone(l.claim('prepare'));self.assertEqual(l.claim('reference')['fighter'],'two')
 def test_plate(self):
  from PIL import Image
  with tempfile.TemporaryDirectory() as d:
   plate(ROOT/'Natsuko/Bald30/clean.png',Path(d));p=Path(d)/'plate.png'
   with Image.open(p) as img:self.assertEqual(img.width,img.height);self.assertEqual(img.mode,'RGBA');self.assertGreater(min(img.getbbox()[:2]),0)
   import numpy as np
   with Image.open(p) as img:
    a=np.asarray(img);self.assertTrue(np.all(a[a[:,:,3]==0,:3]==255))
if __name__=='__main__':unittest.main()
