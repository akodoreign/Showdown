"""Offline graph-wiring check against the installed Wan batch script. No queue or GPU."""
import argparse, importlib.util, json
from pathlib import Path
from verify import H,verify,require

def check(renderer):
    verify();spec=importlib.util.spec_from_file_location('wan_card_graph_reader',renderer)
    if not spec or not spec.loader:raise RuntimeError('missing Wan batch renderer')
    module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
    shots=json.loads((H/'shots.json').read_text());hist={}
    for s in shots:
        basename=Path(s['image']).name;g=module.build_graph(s,basename);inp=lambda n:g[str(n)]['inputs'];name=s['name']
        require(g['12']['class_type']=='LoadImage' and inp(12)['image']==basename and inp(7)['start_image']==['12',0],name+': start frame not wired');require(inp(7)['width']==1280 and inp(7)['height']==704 and inp(7)['length']==s['length'] and inp(10)['fps']==24,name+': wrong video shape');require(inp(5)['text']==s['prompt'] and inp(6)['text']==s['negative'] and inp(8)['positive']==['5',0] and inp(8)['negative']==['6',0] and inp(8)['seed']==s['seed'] and inp(11)['filename_prefix']=='wan-batch/'+name,name+': conditioning or prefix mismatch');hist[s['length']]=hist.get(s['length'],0)+1
    return {'rendered':False,'checked_graphs':len(shots),'frame_counts':hist,'fps':24}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('renderer',nargs='?',default='C:/AI/wan-batch/render_shots.py');print(json.dumps(check(p.parse_args().renderer)))
