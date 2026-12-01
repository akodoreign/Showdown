"""Contact sheet of RGBA images over grey: python tools/sheet.py out.png img1 img2 ... [--cols N] [--size S]"""
import sys
from PIL import Image, ImageDraw
args = sys.argv[1:]
cols = int(args[args.index('--cols') + 1]) if '--cols' in args else 4
size = int(args[args.index('--size') + 1]) if '--size' in args else 384
files = [a for a in args[1:] if not a.startswith('--') and not a.isdigit()]
rows = (len(files) + cols - 1) // cols
sheet = Image.new('RGB', (cols * size, rows * size), (110, 110, 120))
for i, f in enumerate(files):
    im = Image.open(f).convert('RGBA').resize((size, size))
    x, y = (i % cols) * size, (i // cols) * size
    sheet.paste(im, (x, y), im)
    ImageDraw.Draw(sheet).text((x + 4, y + 4), "/".join(f.replace(chr(92), "/").split("/")[-2:]), fill=(255, 255, 0))
sheet.save(args[0]); print(args[0])
