from test_line import TestLine
from board import server
import unittest,threading,urllib.request as u,json,time
class Web(unittest.TestCase):
 setUp=TestLine.setUp
 def test_votes(self):
  s=server(self.l,0);self.addCleanup(s.server_close);self.addCleanup(s.shutdown);threading.Thread(target=s.serve_forever,daemon=True).start();base='http://127.0.0.1:'+str(s.server_port);j=self.l.claim('prepare');p=self.root/'sample';p.write_bytes(b'test');self.l.publish(j,p,p);self.assertEqual(u.urlopen(base+'/image/1').read(),b'test');r=u.Request(base+'/vote',data=b'{"id":1,"choice":"remake"}',headers={'Content-Type':'application/json','X-Review':'local','Origin':'http://invalid.example'});self.assertRaises(u.HTTPError,u.urlopen,r);r.add_header('Origin',base);self.assertEqual(u.urlopen(r).status,200);self.assertRaises(u.HTTPError,u.urlopen,r);self.assertEqual(json.load(u.urlopen(base+'/state'))['score'],1)
if __name__=='__main__':unittest.main()
