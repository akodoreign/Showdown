import unittest,tempfile,json
from pathlib import Path
from line import Line
class TestLine(unittest.TestCase):
 def setUp(self):
  t=tempfile.TemporaryDirectory();self.addCleanup(t.cleanup);self.root=Path(t.name);self.ledger=self.root/'scores.json';self.ledger.write_text(json.dumps({'events':[{'points':1},{'points':1}]}));self.l=Line(self.root,self.ledger);self.l.seed([dict(fighter=n,item=i,seed=i,version=1) for i,n in enumerate(['one','two','three'],1)])
 def ready(self):
  j=self.l.claim('prepare');self.a=self.root/'model';self.a.write_bytes(b'fixture');p=self.root/'preview';p.write_bytes(b'preview');self.l.publish(j,self.a,p,100);return j['id']
 def test_live(self):
  i=self.ready();self.assertEqual(self.l.claim('prepare')['fighter'],'two');self.l.vote(i,'great',101);self.assertEqual(self.l.state(102)['score'],3);self.assertRaises(ValueError,self.l.vote,i,'remake',102)
 def test_timeout(self):
  i=self.ready();self.assertEqual(self.l.state(3699)['cards'][0]['status'],'review');s=self.l.state(3700);self.assertEqual(s['score'],2);self.assertEqual(s['cards'][0]['status'],'provisional');Line(self.root,self.ledger).vote(i,'remake',3800);self.assertEqual(self.l.state(3801)['score'],1)
 def test_requeue(self):
  i=self.ready();self.l.vote(i,'remake',105);self.assertEqual([self.l.claim('prepare')['fighter'] for _ in range(2)],['two','three']);j=self.l.claim('prepare');self.assertEqual((j['fighter'],j['version']),('one',2));self.assertNotEqual(j['seed'],1);self.assertIsNone(self.l.claim('prepare'));self.assertEqual(self.l.state(106)['score'],1)
 def test_stale(self):
  i=self.ready();self.a.write_bytes(b'changed');self.assertRaises(ValueError,self.l.vote,i,'great',102);self.assertEqual(self.l.state(103)['score'],2)
if __name__=='__main__':unittest.main()
