"""Make a labeled index of actual runtime stage paintings and older arena refs."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageOps
import json
HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[2]
stages=json.loads((ROOT/'assets/stages/stages.json').read_text())
if __name__=='__main__':
    for label,fn in [('stage',lambda k:ROOT/f'assets/stages/{k}.webp'),('ref',lambda k:ROOT/f'art/arena_refs/{k}.png')]:
        out=Image.new('RGB',(4*400,3*250),'#242424');d=ImageDraw.Draw(out)
        for i,k in enumerate(stages):
            path=fn(k)
            if not path.exists():continue
            with Image.open(path) as im:
                print(k,im.size);thumb=ImageOps.contain(im,(400,224));x=i%4*400;y=i//4*250;out.paste(thumb,(x,y));d.text((x+4,y+225),k,fill='white')
        out.save(HERE/f'{label}-source-board.jpg',quality=89)
