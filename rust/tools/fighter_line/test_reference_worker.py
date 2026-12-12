"""CPU-only: real pinned roster art, temporary outputs, no live Comfy calls."""
import hashlib
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from PIL import Image, ImageChops

try:
    import reference_worker as w
except ModuleNotFoundError as error:
    if error.name != 'reference_worker':
        raise
    w = None

ROOT = Path.home() / 'Documents' / 'Showdown-Fighter-Rebuild'
BUSTS = Path.home() / 'OneDrive/Documents/GitHub/Showdown/assets/busts'


def jobs():
    for i, row in enumerate(json.loads((ROOT / 'whole-figure-briefs-01.json').read_text())):
        yield dict(row, item=i+1, version=1, seed=600+i, bust=str(BUSTS/row['fighter']/'neutral.png'))


class WorkerTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(dir=Path.home()/'AppData/Local/hermes/cache/scratch')
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.j = next(j for j in jobs() if j['fighter'] == 'rensei')

    def test_bust_affects_skin_not_silhouette_or_cloth(self):
        original = w.prepare(self.j,self.folder/'a')
        other = self.folder/'rensei'/'neutral.png'
        other.parent.mkdir()
        with Image.open(self.j['bust']) as im:
            r,g,b,a = im.convert('RGBA').split()
            Image.merge('RGBA',(r.point(lambda x:x//2),g,b,a)).save(other)
        revised = w.prepare(dict(self.j,bust=str(other)),self.folder/'b')
        with Image.open(original) as a, Image.open(revised) as b:
            self.assertNotEqual(a.crop((335,72,490,220)).tobytes(), b.crop((335,72,490,220)).tobytes())
            self.assertEqual(a.crop((360,325,470,460)).tobytes(), b.crop((360,325,470,460)).tobytes())

    def test_rejects_bad_lineage_before_writing(self):
        for change in (dict(art_sha256='0'*64), dict(bust_sha256='1'*64), dict(fighter='gendo'),
                       dict(reference='old.glb'),dict(seed=True), dict(version=0)):
            with self.subTest(change=change), self.assertRaises(ValueError):
                w.prepare(dict(self.j,**change),self.folder)
        self.assertFalse(list(self.folder.iterdir()))

    def test_routed_graph_has_individual_identity_and_one_fresh_sampler(self):
        self.assertTrue(hasattr(w,'build_graph'), 'missing local reference graph')
        texts = set()
        for j in jobs():
            graph = w.build_graph(j,'verified-guide.png')
            self.assertEqual(graph['1']['inputs']['ckpt_name'],'NoobAI-XL-v1.1.safetensors')
            sample = graph['6']['inputs']
            self.assertEqual(sample['seed'], j['seed'])
            self.assertEqual(graph[sample['latent_image'][0]]['inputs']['pixels'], ['2',0])
            self.assertEqual(graph['2']['inputs']['image'],'verified-guide.png')
            self.assertEqual(sum(n['class_type']=='KSampler' for n in graph.values()),1)
            pos,neg = [graph[sample[k][0]]['inputs']['text'] for k in ('positive','negative')]
            for word in ('bare scalp','adult','opaque','indigo','leggings','full body'):
                self.assertIn(word,pos)
            for word in ('shortcut','nude','hair','headband','armor'):
                self.assertIn(word,neg)
            texts.add(pos.replace(j['fighter'],''))
            if j['fighter']=='rensei': self.assertIn('blue eyes',pos)
            if j['fighter']=='shogen': self.assertIn('beard',pos)
        self.assertEqual(len(texts),15)

    def test_generation_recovers_lost_post_reply_and_reuses_pinned_output(self):
        self.assertTrue(hasattr(w,'generate'),'missing resumable generator')
        guide = w.prepare(self.j,self.folder).read_bytes()
        sent = []
        upload = []
        def respond(request, timeout):
            from urllib.parse import urlsplit,parse_qs
            u = urlsplit(request.full_url)
            self.assertEqual(u.hostname,'127.0.0.1')
            self.assertIn(u.port, (8188,8189))
            if u.path=='/queue': result={'queue_running':[], 'queue_pending':[]}
            else:
                self.assertEqual(u.port,8188)
                if u.path=='/models/checkpoints': result=[w.CHECKPOINT]
                elif u.path=='/upload/image':
                    self.assertIn(guide, request.data)
                    name=request.data.split(b'filename="')[1].split(b'"')[0].decode()
                    upload.append(name); result={'name':name,'type':'input','subfolder':''}
                elif u.path=='/prompt':
                    p=json.loads(request.data); sent.append(p)
                    self.assertEqual(p['prompt']['2']['inputs']['image'],upload[0]);raise TimeoutError('lost reply')
                elif u.path.startswith('/history/'):
                    p,=sent; pid=p['prompt_id'];self.assertEqual(u.path,'/history/'+pid)
                    result={pid:{'prompt':[0,pid,p['prompt']], 'status':{'status_str':'success','completed':True},
                                 'outputs':{'8':{'images':[{'filename':'fixture.png','type':'temp','subfolder':''}]}}}}
                elif u.path=='/view':
                    q=parse_qs(u.query);expected=upload[0] if q['type']==['input'] else 'fixture.png'
                    self.assertEqual(q['filename'],[expected]);return io.BytesIO(guide)
                elif u.path=='/free': result={}
                else: self.fail('unexpected network route '+u.path)
            return io.BytesIO(json.dumps(result).encode())
        with patch.object(w,'urlopen',side_effect=respond),patch.object(w,'_guard'):
            with self.assertRaisesRegex(TimeoutError,'lost reply'): w.generate(self.j,self.folder)
            out=w.generate(self.j,self.folder)
            self.assertEqual(out.read_bytes(),guide)
        with patch.object(w,'urlopen',side_effect=AssertionError('cache used network')):
            self.assertEqual(w.generate(self.j,self.folder),out)
            with self.assertRaisesRegex(ValueError,'lineage'): w.generate(dict(self.j,seed=self.j['seed']+1),self.folder)
            out.write_bytes(b'changed')
            with self.assertRaisesRegex(ValueError,'hash'): w.generate(self.j,self.folder)
        self.assertEqual((len(sent),len(upload)),(1,1))

    def test_lock_ownership_disk_memory_and_competing_process_are_fail_closed(self):
        self.assertTrue(hasattr(w,'_guard'),'missing admission checks')
        from types import SimpleNamespace as NS
        import os
        lock=self.folder/'lock';j=dict(self.j,id=72)
        with patch.object(w,'LOCK',lock),patch.object(w.psutil,'disk_usage',return_value=NS(free=40<<30)) as disk, patch.object(w.psutil,'virtual_memory',return_value=NS(available=11<<30)) as ram,patch.object(w.psutil,'process_iter',return_value=[]) as procs:
            for tag in ('line34-7-reference-1',f'line34-72-shape-{os.getpid()}',f'line34-70-reference-{os.getpid()}'):
                lock.write_text(json.dumps({'job':tag}))
                with self.assertRaisesRegex(RuntimeError,'lock'): w._guard(j,self.folder)
            lock.write_text(json.dumps({'job':f'line34-72-reference-{os.getpid()}'}));w._guard(j,self.folder)
            ram.return_value=NS(available=9<<30)
            with self.assertRaisesRegex(RuntimeError,'RAM'): w._guard(j,self.folder)
            ram.return_value=NS(available=11<<30);disk.return_value=NS(free=30<<30)
            with self.assertRaisesRegex(RuntimeError,'disk'): w._guard(j,self.folder)
            disk.return_value=NS(free=40<<30);procs.return_value=[NS(info={'name':'blender.exe'})]
            with self.assertRaisesRegex(RuntimeError,'process'): w._guard(j,self.folder)

    def test_output_gate_rejects_missing_leggings_or_top(self):
        self.assertTrue(hasattr(w,'_validate_output'),'missing garment acceptance gate')
        from PIL import ImageDraw
        guide=w.prepare(self.j,self.folder).read_bytes();w._validate_output(guide,guide)
        for box in ((300,280,532,480),(240,640,590,1040)):
            with Image.open(io.BytesIO(guide)) as im:
                ImageDraw.Draw(im).rectangle(box,fill=(205,154,124));buf=io.BytesIO();im.save(buf,format='PNG')
            with self.assertRaisesRegex(ValueError,'clothing'): w._validate_output(buf.getvalue(),guide)

    def test_malformed_queue_is_not_treated_as_idle(self):
        for malformed in ('',{},None):
            with self.subTest(malformed=malformed), patch.object(w,'_api',return_value={'queue_running':malformed,'queue_pending':[]}):
                with self.assertRaisesRegex(ValueError,'queue'): w._idle()

    def test_low_memory_interrupt_targets_only_the_recorded_job(self):
        from types import SimpleNamespace as NS
        state={}; calls=[];pid='ours'
        def api(route,data=None):
            calls.append((route,data))
            if route.startswith('history'): return {pid:{'done':True}} if len(calls)>2 else {}
            self.assertEqual((route,data),('interrupt',{'prompt_id':pid}));return {}
        with patch.object(w,'_api',side_effect=api), patch.object(w,'_queue',return_value=({pid,'other'},set())),patch.object(w.psutil,'virtual_memory',return_value=NS(available=8<<30)), patch.object(w.time,'sleep'):
            self.assertEqual(w._wait(pid,state,self.folder/'state.json'),{'done':True})
            self.assertTrue(state['interrupted'])

    def test_dark_wig_cannot_pass_the_bare_scalp_gate(self):
        from PIL import ImageDraw
        raw=w.prepare(self.j,self.folder).read_bytes()
        with Image.open(io.BytesIO(raw)) as im:
            ImageDraw.Draw(im).ellipse((352,52,481,173),fill=(26,17,13))
            stream=io.BytesIO();im.save(stream,format='PNG')
        with self.assertRaisesRegex(ValueError,'scalp'): w._validate_output(stream.getvalue(),raw)

    def test_first_submit_cannot_overwrite_a_concurrent_receipt(self):
        marker=self.folder/'reference-receipt.json'
        def upload(raw,name): marker.write_bytes(b'other caller holds this job')
        def api(route,*args,**kwargs):
            if route=='models/checkpoints': return [w.CHECKPOINT]
            self.fail('duplicate prompt submission')
        with patch.object(w,'_guard'),patch.object(w,'_idle',return_value=True),patch.object(w,'_upload',side_effect=upload),patch.object(w,'_api',side_effect=api):
            with self.assertRaisesRegex(RuntimeError,'concurrent'): w.generate(self.j,self.folder)
        self.assertEqual(marker.read_bytes(),b'other caller holds this job')

    def test_cloth_does_not_cover_beard_chin_or_fingertips(self):
        # Coordinates in each named original, transferred through the alpha crop.
        anchors={'shogen':[(396,164)], 'tamotsu':[(389,151),(203,451)],
                 'yosai':[(389,147),(206,448),(557,448)]}
        for j in jobs():
            if j['fighter'] not in anchors: continue
            with Image.open(j['reference']) as src, Image.open(w.prepare(j,self.folder/j['fighter'])) as guide:
                a=src.getchannel('A').point(lambda p: 255 if p>=100 else 0); x,y,X,Y=a.getbbox()
                s=min((832-96)/(X-x),(1216-128)/(Y-y));dx=(832-round((X-x)*s))//2;dy=(1216-round((Y-y)*s))//2
                for xx,yy in anchors[j['fighter']]:
                    p=guide.getpixel((round(dx+(xx-x)*s),round(dy+(yy-y)*s)));q=src.getpixel((xx,yy))[:3]
                    with self.subTest(fighter=j['fighter'],point=(xx,yy)):
                        self.assertLess(max(abs(c-d) for c,d in zip(p,q)),35)

    def test_resuming_inflight_work_requires_parent_lock_before_any_request(self):
        with patch.object(w,'_guard'),patch.object(w,'_idle',return_value=True),patch.object(w,'_upload'),patch.object(w,'_api',side_effect=[[w.CHECKPOINT],TimeoutError('lost reply')]):
            with self.assertRaises(TimeoutError): w.generate(self.j,self.folder)
        with patch.object(w,'LOCK',self.folder/'absent'),patch.object(w,'urlopen',side_effect=AssertionError('request without parent lock')):
            with self.assertRaisesRegex(RuntimeError,'lock'): w.generate(self.j,self.folder)

    def test_prepare_all_real_figures_are_padded_and_clothed(self):
        self.assertTrue(hasattr(w, 'prepare'), 'missing offline preparation')
        seen = set()
        for j in jobs():
            with self.subTest(fighter=j['fighter']):
                guide = w.prepare(j, self.folder/j['fighter'])
                with Image.open(guide) as im:
                    self.assertEqual((im.format, im.mode, im.size), ('PNG','RGB',(832,1216)))
                    bg = Image.new('RGB', im.size, im.getpixel((0,0)))
                    x,y,X,Y = ImageChops.difference(im,bg).getbbox()
                    self.assertGreater(min(x, y, 832-X, 1216-Y), 35)
                    self.assertGreater(Y-y, 1000)
                    for dy in (.22, .35, .42, .68, .85):
                        line = im.crop((x, round(y+(Y-y)*dy), X, round(y+(Y-y)*dy)+1))
                        self.assertGreater(sum(b>r*1.35 and b>g*1.15 for r,g,b in zip(*[iter(line.tobytes())]*3)), 30)
                    w._validate_output(guide.read_bytes(),guide.read_bytes())
                    seen.add(hashlib.sha256(im.tobytes()).digest())
        self.assertEqual(len(seen), 15)


if __name__ == "__main__":
    unittest.main()
