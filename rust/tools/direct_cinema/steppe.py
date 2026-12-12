"""Replace the three native 4x3 animation atlases without changing their UV ABI."""
import json, shutil
import hawk
import numpy as np
from PIL import Image
from render import ROOT,DEST,sha,cv,inventory
from publication import checked,batch

out=ROOT/'art/setpieces/prepared'
records=json.loads(checked(ROOT,DEST/'steppe/index.json').read_text())['shots']
rows={r['name']:r for r in records}
sources=inventory('steppe')
if len(records)!=3 or set(rows)!={s['name'] for s in sources}:raise ValueError('Steppe roster')
for shot in sources:
    row=rows[shot['name']]
    if (row['path']!='assets/cinematics/steppe/'+shot['name']+'.mp4' or
        row['source']!=shot['image'] or row['source_sha256']!=shot['source_sha256'] or
        row['frames']!=96 or row['fps']!=24):raise ValueError(shot['name'])
manifest=json.loads(checked(ROOT,out/'manifest.json').read_text(encoding='utf8'))
manifest['loops']=[]
def bake(work,kind,src,w,h,pad,opacity):
    r=rows['steppe_'+src];video=checked(ROOT,ROOT/r['path']);assert sha(video)==r['sha256']
    cap=cv.VideoCapture(str(video));tiles=[];seen=set()
    y,x=np.indices((h,w));fade=np.clip(np.minimum.reduce([x,y,w-1-x,h-1-y])/pad,0,1);fade=fade*fade*(3-2*fade)
    for i in range(r['frames']):
        ok,img=cap.read();assert ok
        if i%8:continue
        if kind=='hawk':
            # The native card banks locally; don't sample an orbit at 12 headings.
            alpha=fade*hawk.alpha(i//8,w,h)
            rgb=np.full((h,w,3),[63,44,55],np.uint8)
            assert 45<np.count_nonzero(alpha>.2)<800
        else:
            patch=img[343:603,115:605] if kind=='grass' else img[93:365,313:743]
            rgb=cv.resize(patch,(w,h),interpolation=cv.INTER_AREA)[:,:,::-1];alpha=fade
        tile=np.dstack([rgb,np.rint(opacity*alpha).astype(np.uint8)])
        seen.add(tile[tile[:,:,3]>0].tobytes());tiles.append(tile)
    cap.release();assert len(tiles)==len(seen)==12
    data=np.vstack([np.hstack(tiles[i:i+4]) for i in range(0,12,4)])
    dest=work/f'steppe_{kind}_card.webp';Image.fromarray(data).save(dest,lossless=True,exact=True,method=6)
    assert np.array_equal(np.asarray(Image.open(dest)),data)
    print(dest.name,sha(dest))
    loop=work/f'steppe_{kind}_loop.mp4';shutil.copyfile(video,loop);assert sha(loop)==r['sha256']
    manifest['loops'].append(dict(source=(ROOT/r['source']).relative_to(out.parent).as_posix(),source_sha256=r['source_sha256'],output='prepared/'+loop.name,output_sha256=sha(loop),atlas='prepared/'+dest.name,atlas_sha256=sha(dest),frames=r['frames'],fps=r['fps'],validation=r['luma_mae'],renderer='rust/tools/direct_cinema/atmosphere.py'))
    if kind=='hawk':
        manifest['loops'][-1]['atlas_renderer']='rust/tools/direct_cinema/hawk.py'
        manifest['loops'][-1]['atlas_renderer_sha256']=sha(ROOT/'rust/tools/direct_cinema/hawk.py')
with batch(ROOT,out,'manifest.json') as folder:
    for spec in [('grass','grass',144,76,19,126),('hawk','hawk',112,82,7,190),('cloud_camp','banners',144,90,25,89)]:
        bake(folder,*spec)
    (folder/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf8')
