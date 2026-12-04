"""Index installed flank receipts or compare two recorded package revisions; uses Pillow only."""
import argparse, csv, hashlib, json, os
from pathlib import Path
from datetime import datetime, timezone
from PIL import Image, ImageDraw
ROOT=Path(__file__).resolve().parents[2]
INDEX=Path(os.environ.get('WARDROBE_TEST_INDEX',Path.home()/'Documents/Codex/2026-12-01/c-users-akodo-onedrive-documents-github/outputs/Traveler-outfits-for-Showdown/Wardrobe-index.json'))
E=INDEX.parent.parent/'Showdown-wardrobe-fit/flank-audit/evidence'
CAT='art/True3d/wardrobe/catalog.json'
def load(p):return json.loads(p.read_bytes())
def digest(p):
 with p.open('rb') as fd:return hashlib.file_digest(fd,'sha256').hexdigest()
def image(r,d,s):
 p=d/r['tiles'];assert digest(p)[:16] in p.name
 with Image.open(p) as im:
  h=r['tileHeight'];return im.crop((0,s['tile']*h,im.width,(s['tile']+1)*h))
def card(r,d):
 s=r['peak'];pic=image(r,d,s);h=pic.height
 board=Image.new('RGB',(590,270),'#20232b');draw=ImageDraw.Draw(board)
 draw.text((8,4),f"{r['fighter']} | {r['outfit']} | {r['glbSha256'][:16]}",fill='white');draw.text((8,22),f"{s['label']} tick {s['tick']}, mf {s['mf']}, facing {s['facing']:+}, {s['anatomical']} flank, view {s['viewDegrees']:+} deg",fill='white');
 for i,label in enumerate(('Core only (arms removed)','Before accessories: cloth','After equipping all layers')):
  draw.text((8+194*i,42),label,fill='#e3dba8');board.paste(pic.crop((i*h,0,(i+1)*h,h)).resize((174,174),Image.Resampling.NEAREST),(8+194*i,60))
 draw.text((8,238),'Teal: covered; red: no panel; orange: behind body; blue: bracketed exterior air.',fill='white');draw.text((8,252),'Same installed package and pose. Equipment A/B, not a before/after repair.',fill='white');p=d/(r['tiles'].split('-tiles')[0]+'-layers.png');board.save(p);return p.name
def compare(a,b):
 old,new=load(a),load(b);assert old['status']!='stale' and new['status']!='stale';assert all(old[k]==new[k] for k in ('fighter','outfit','bodySha256','source'));assert old['glbSha256']!=new['glbSha256'],'No different installed revision; do not label a same-byte replay a repair.'
 s=old['peak'];key=('label','facing','anatomical','viewDegrees','tick','mf','poseSha','camera','bindGate');m=[t for t in new['samples'] if all(t[k]==s[k] for k in key)];assert len(m)==1,'No identical captured pose and camera';t=m[0];
 ignored={CAT,old['file']};different=[p for p in old['pins'].keys()|new['pins'].keys() if p not in ignored and new['pins'].get(p)!=old['pins'].get(p)];assert not different,'Other loaded inputs changed; cannot isolate a repair: '+str(different)
 board=Image.new('RGB',(550,260),'#24262c');draw=ImageDraw.Draw(board);draw.text((8,5),f"{old['fighter']} / {old['outfit']}: matched dressed flank",fill='white');
 for i,(r,d,sam,label) in enumerate(((old,a.parent,s,'BEFORE'),(new,b.parent,t,'AFTER'))):
  pic=image(r,d,sam);h=pic.height;board.paste(pic.crop((2*h,0,3*h,h)).resize((176,176),Image.Resampling.NEAREST),(8+270*i,48));draw.text((8+270*i,28),label+' '+r['glbSha256'][:16],fill='white');draw.text((8+270*i,228),f"Largest exposed region: {sam['largest']} px",fill='white');
 dest=E/new['fighter']/new['outfit']/(old['glbSha256'][:12]+'-vs-'+new['glbSha256'][:12]+'.png');board.save(dest);record={'fighter':new['fighter'],'outfit':new['outfit'],'before':str((a.parent/old['archive']).relative_to(E)),'after':str((b.parent/new['archive']).relative_to(E)),'beforeSha256':old['glbSha256'],'afterSha256':new['glbSha256'],'poseAndCamera':{k:s[k] for k in key},'beforeLargest':s['largest'],'afterLargest':t['largest'],'afterMaxAllSamples':max(q['largest'] for q in new['samples']),'nonPackagePinDifferences':different,'pngSha256':digest(dest),'approval':False};dest.with_suffix('.json').write_text(json.dumps(record,indent=2)+'\n',encoding='utf-8');print(dest, '|',s['label'],s['facing'],s['anatomical'],s['viewDegrees'],'deg, region',s['largest'],'->',t['largest'])
def index():
 cat=load(ROOT/CAT)['fighters'];rows=[];cache={};summary=[]
 for f,rs in cat.items():
  for row in rs:
   d=E/f/row['id'];p=d/'receipt.json';r=load(p);assert (r['fighter'],r['outfit'])==(f,row['id']);live=digest(ROOT/row['file']);ss=r['samples'];assert len(ss)==72 and len({(s['label'],s['facing'],s['anatomical'],s['viewDegrees']) for s in ss})==72
   for s in ss:
    c=s['counts'];assert sum(c['isolated'].values())==c['target'] and sum(c['clothOnly'].values())==sum(c['dressed'].values())==c['visible'] and c['visible']+c['bodyOccluded']==c['target']
   st=r['status'] if live==row['sha256']==r['glbSha256'] and digest(ROOT/r['bodyFile'])==r['bodySha256'] else 'stale';drift=[]
   for name,h in r['pins'].items():
    if name in {CAT,row['file']}:continue
    if name not in cache:cache[name]=digest(ROOT/name)
    if cache[name]!=h:drift.append(name)
   s=r['peak'];out={'fighter':f,'outfit':row['id'],'sha256':r['glbSha256'],'catalogAndGLBMatch':live==r['glbSha256']==row['sha256'],'status':st,'snapshot':'runtime changed after receipt' if drift else 'pins current','sampleCount':len(ss),'smallestVisibleGate':min(t['counts']['visible'] for t in ss),'largestDressedRegion':s['largest'],'maxNoPanelPixels':max(t['counts']['dressed'].get('open',0) for t in ss),'maxBracketedExterior':max(t['bracketed'] for t in ss),'maxAlphaCutout':max(t['counts']['dressed'].get('alpha',0) for t in ss),'minTwistSweepDeg':round(min(max(abs(t['twistFromIdle']) for t in ss if t['facing']==face) for face in [1,-1]),2),'peakLabel':s['label'],'peakTick':s['tick'],'facing':s['facing'],'flank':s['anatomical'],'view':s['viewDegrees'],'frame':s['mf'],'archive':str((d/r['archive']).relative_to(E).as_posix()),'diagnostic':str((d/card(r,d)).relative_to(E).as_posix()),'otherPinDrift':';'.join(drift)};rows.append(out)
 assert len(rows)==60;outp=E/'screen-index.csv';tmp=outp.with_suffix('.tmp');
 with tmp.open('w',newline='',encoding='utf-8') as fd:
  w=csv.DictWriter(fd,fieldnames=list(rows[0]));w.writeheader();w.writerows(rows)
 tmp.replace(outp);print(json.dumps({'index':str(outp),'utc':datetime.now(timezone.utc).isoformat(),'designs':len(rows),'samples':sum(r['sampleCount'] for r in rows),'anyExposed':sum(r['largestDressedRegion']>0 for r in rows),'anyNoPanel':sum(r['maxNoPanelPixels']>0 for r in rows),'staleAtReceiptOrOutfitChange':sum(r['status']=='stale' for r in rows),'runtimeDriftAfterReceipt':sum(bool(r['otherPinDrift']) for r in rows)}))
if __name__=='__main__':
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--compare',nargs=2,type=Path,metavar=('BEFORE_JSON','AFTER_JSON'));args=ap.parse_args();compare(*args.compare) if args.compare else index()
