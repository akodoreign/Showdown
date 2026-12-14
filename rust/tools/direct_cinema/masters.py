"""Make separate lossless YUV masters for loop-seam review; never replace viewing copies."""
from pathlib import Path
import json
import atmosphere
from render import DEST,ROOT,render,inventory,sha,checked,batch


def build(parent):
    records=[]
    with batch(parent,parent/'Showdown-Loop-Masters','index.json') as work:
        for group in ('locations','steppe','menu'):
            index=json.loads(checked(ROOT,DEST/group/'index.json').read_text())
            assert index['renderer_sha256']==sha(Path(atmosphere.__file__))
            for row,shot in zip(index['shots'],inventory(group),strict=True):
                assert row['name']==shot['name'] and row['source_sha256']==shot['source_sha256']
                before=row['luma_mae']
                if before['wrap']<=before['peak']:continue
                new,_=render(group,shot,atmosphere,work,lossless=True)
                new['path']=shot['name']+'.mp4'
                new['before']=before
                new['within_peak']=new['luma_mae']['wrap']<=new['luma_mae']['peak']
                records.append(new)
        (work/'index.json').write_text(json.dumps(records,indent=2)+'\n')
    print('Reviewed',len(records),'within peak',sum(r['within_peak'] for r in records))

if __name__=='__main__':build(Path.home()/'Documents')
