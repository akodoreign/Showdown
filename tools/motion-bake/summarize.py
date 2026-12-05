from pathlib import Path
import numpy as np,json
from PIL import Image,ImageDraw
w=Path('work/mixamo-native/private')
for p in sorted(w.glob('qa-batch*.json')):
 d=json.loads(p.read_text())['rows'];ts=sorted({k.split('/')[1]for k in d});panel=Image.new('RGB',(500,len(ts)*101));draw=ImageDraw.Draw(panel)
 for j,t in enumerate(ts):
  ix=list(d).index('gendo/'+t);im=Image.open(w/(p.stem+'-frames')/f'{ix:04d}.jpg');im.thumbnail((480,80));panel.paste(im,(0,j*101+16));draw.text((2,j*101),t,fill='white')
 panel.save(w/(p.stem+'-gendo.jpg'))
for p in sorted(Path('C:/Users/akodo/Downloads').glob('*.fbx')):print(p.stem)
