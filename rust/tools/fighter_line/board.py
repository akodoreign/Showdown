from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from line import Line,roster,Path,json,re,sha,HOME
import threading,subprocess,sys

def server(line,port=8794):
 class Handler(BaseHTTPRequestHandler):
  def log_message(self,*args):pass
  def send(self,body,kind='application/json',status=200):
   self.send_response(status);self.send_header('Content-Type',kind);self.send_header('Cache-Control','no-store');self.send_header('X-Frame-Options','DENY');self.send_header('X-Content-Type-Options','nosniff');self.send_header('Content-Length',str(len(body)));self.end_headers()
   try:self.wfile.write(body)
   except ConnectionError:pass
  def local(self):return self.headers.get('Host')=='127.0.0.1:'+str(self.server.server_port)
  def do_GET(self):
   if not self.local():return self.send_error(403)
   if self.path=='/':return self.send(Path(__file__).with_name('board.html').read_bytes(),'text/html; charset=utf-8')
   if self.path=='/state':return self.send(json.dumps(line.state()).encode())
   m=re.fullmatch('/image/([0-9]{1,9})',self.path)
   if m:
    with line.db() as c:r=c.execute('SELECT image,picture FROM jobs WHERE id=?',(int(m[1]),)).fetchone()
    if r and r['image'] and sha(r['image'])==r['picture']:return self.send(Path(r['image']).read_bytes(),'image/png')
   self.send_error(404)
  def do_POST(self):
   if not self.local() or self.path!='/vote' or self.headers.get('Origin')!='http://'+self.headers['Host'] or self.headers.get('X-Review')!='local' or self.headers.get_content_type()!='application/json':return self.send_error(403)
   try:
    n=int(self.headers.get('Content-Length','0'))
    if not 0<n<=256:raise ValueError('Invalid size')
    d=json.loads(self.rfile.read(n))
    if not isinstance(d,dict) or type(d.get('id'))!=int or not 0<d['id']<10**9:raise ValueError('Invalid ID')
    line.vote(d['id'],d.get('choice'))
   except (ValueError,OSError) as exc:return self.send(str(exc).encode(),'text/plain',409)
   self.send(b'{"ok":true}')
   if line.ledger.name=='REVIEW-SCORE-0991.json':subprocess.run([sys.executable,'-B',str(HOME/'Documents/Showdown-Progress/refresh.py')],stdout=subprocess.DEVNULL)
 return ThreadingHTTPServer(('127.0.0.1',port),Handler)

def launch():
 line=Line();jobs=roster();jobs[0]['initial']='cleanup';line.seed(jobs);s=server(line);print('Review board ready',s.server_address,flush=True)
 def expire():
  while True:
   threading.Event().wait(1)
   with line.db() as c:
    import time
    line.expire(c,time.time())
 threading.Thread(target=expire,daemon=True).start();s.serve_forever()
if __name__=='__main__':launch()
