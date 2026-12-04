"""Show the user's crop next to actual Natsuko samples; no asserted frame match."""
from pathlib import Path
from PIL import Image,ImageDraw
import importlib.util
spec=importlib.util.spec_from_file_location('report',Path(__file__).with_name('wardrobe-flank-report.py'));assert spec is not None and spec.loader is not None
report=importlib.util.module_from_spec(spec);spec.loader.exec_module(report)
E=report.E;d=E/'natsuko/01-indigo-lamellar';r=report.load(d/'receipt.json');assert r['status']!='stale';ref=E.parent.parent/'shoulder-review/user-references/side-waist-gap.png';board=Image.new('RGB',(672,274),'#25272c');p=ImageDraw.Draw(board)
p.text((8,5),'Hiruma Natsuko / 01-indigo-lamellar  |  user contour vs installed flank',fill='white');p.text((8,25),'Original crop (nearest-neighbor)',fill='white');p.text((226,25),'Registered front assembly',fill='white');p.text((432,25),'Dressed: most bracketed exterior air',fill='white');
with Image.open(ref) as im:board.paste(im.convert('RGB').resize((175,115),Image.Resampling.NEAREST),(8,60))
with Image.open(r['source']['path']) as im:
 im.thumbnail((180,178));board.paste(im,(240,44),im.convert('RGBA').getchannel('A'))
s=max(r['samples'],key=lambda v:v['bracketed']);tile=report.image(r,d,s);h=tile.height;board.paste(tile.crop((2*h,0,3*h,h)).resize((176,176),Image.Resampling.NEAREST),(432,44));p.text((8,225),f"{s['label']} tick {s['tick']}, facing {s['facing']:+}, {s['anatomical']}, angle {s['viewDegrees']:+}; blue exterior pixels: {s['bracketed']}; peak exposed patch all views: {r['peak']['largest']} px.",fill='white');p.text((8,242),'Different framing. The crop does not identify the actor, pose, or whether the light area is background.',fill='white');p.text((8,256),'GLB '+r['glbSha256'][:16]+' | crop SHA '+report.digest(ref)[:16],fill='white');dest=d/'user-crop-vs-current.png';board.save(dest);print(dest)
