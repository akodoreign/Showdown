"""Build a legible PNG from the embedded CPU triangle panels. No browser or GPU."""
import base64
import io
import sys
from pathlib import Path
from xml.etree import ElementTree as ET
from PIL import Image, ImageDraw, ImageFont

def main(folder):
    if folder.is_relative_to(Path(__file__).resolve().parents[2]):
        raise SystemExit("Use a QA folder outside the checkout")
    rows = [("natsuko", 0, "Hiruma | waist-high shaft"), ("katsuo", 0, "Katsuo | long blade"),
            ("yosai", 0, "Yosai | turning kick"), ("natsuko", 1, "Hiruma | rising shaft"),
            ("sachiko", 1, "Sachiko | rising club"), ("yosai", 1, "Yosai | rising fist"),
            ("natsuko", 4, "Hiruma vs Rensei | A throw break")]
    sheet = Image.new("RGB", (1200, 65+len(rows)*195), "#171b23")
    draw = ImageDraw.Draw(sheet); font=ImageFont.load_default(size=17)
    draw.text((10,6),"Showdown | tracking strike, rising mid and throw break",font=font,fill="white")
    draw.text((10,30),"Installed native poses | CPU triangles, not game shaders | facing right | cyan = left forearm/hand",font=font,fill="#a9c3d7")
    for i,(actor,row,title) in enumerate(rows):
        nodes=list(ET.parse(folder/(actor+'.svg')).getroot().iter('{http://www.w3.org/2000/svg}image'))
        y=65+195*i
        labels=['Loaded','First active','Last active','Recovered'] if i<6 else ['Bound','Break input','Release +7','Neutral +22']
        cols=[1,2,3,4] if i<6 else [0,1,3,4]
        for c,(col,label) in enumerate(zip(cols,labels)):
            panel=Image.open(io.BytesIO(base64.b64decode(nodes[5*row+col].attrib['href'].split(',')[1])))
            sheet.paste(panel.crop((0,22,300,201)),(300*c,y+17));draw.text((300*c+5,y),title if c==0 else label,font=font,fill='white')
        # The first column is the load or the held pose.
    sheet.save(folder/'comparison.png')

if __name__=='__main__': main(Path(sys.argv[1]).resolve())
