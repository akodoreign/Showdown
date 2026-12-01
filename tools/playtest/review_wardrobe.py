"""Verify that the live-match cards cover the installed assets; assemble review sheets."""
import argparse
import hashlib
import json
import shutil
from pathlib import Path
from statistics import median

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageOps


ROOT = Path(__file__).resolve().parents[2]
ART = ROOT / "art" / "True3d"


def outline_spans(im):
    channels = ImageChops.difference(im, Image.new("RGB", im.size, im.getpixel((0, 0)))).split()
    mask = ImageChops.lighter(ImageChops.lighter(*channels[:2]),channels[2])
    mask = mask.point(lambda c: 255 if c>10 else 0).filter(ImageFilter.MedianFilter(3))
    result = {}
    for label, y in (("upper jacket and arms",260),("waist",330),("hip yoke",380),("upper legs",405),("knees",470)):
        spans = []
        for row in range(y-3,y+4):
            x0, _, x1, _ = mask.crop((0,row,im.width,row+1)).getbbox()
            spans.append(x1-x0)
        result[label] = {"row":y,"width":median(spans)}
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--source", type=Path, help="Original v41 staging folder for the matched-pose comparison")
    parser.add_argument("--previous-miko", type=Path, help="Previous in-game Miko contact sheet for the rear-kick comparison")
    args = parser.parse_args()
    out = args.directory
    report = json.loads((out / "report.json").read_text())
    catalog = json.loads((ART / "tailoring" / "catalog.json").read_text())
    keys = [(r["actor"], r["costume"]) for r in catalog]
    result = {(r["actor"], r["costume"]): r for r in report["results"]}
    if report["errors"] or len(result) != len(report["results"]) or set(result) != set(keys):
        raise ValueError("Incomplete, duplicate, or failed browser results")
    cache = {}

    def digest(file):
        if file not in cache:
            cache[file] = hashlib.sha256(file.read_bytes()).hexdigest()
        return cache[file]

    for (actor, costume), row in result.items():
        files = {"body": ART / actor / "combat-body.glb", "clothing": ART / "tailoring" / f"{actor}-{costume}.glb",
                 **{p.name: p for p in (ART / "tailoring").glob("*.png")},
                 **{k: ROOT / "js" / filename for k, filename in
                    (("renderer", "live-fighter.js"), ("bind", "live-skin.js"), ("garments", "tailoring.js"),
                     ("match", "game.js"), ("rig", "showdown-rig.json"), ("scale", "body-scale.js"),
                     ("pose", "fighter-pose.js"), ("fighter", "fighter.js"))}}
        if any(digest(file) != row["sha256"][key] for key, file in files.items()):
            raise ValueError(f"{actor}/{costume}: game input changed after the capture")
        n = row["triangles"]
        if not (n[0] > n[1] > n[2] > n[3] == 0) or row["rangeOfMotion"] != ["block", "crouch", "jump", "heavy_w"]:
            raise ValueError(f"{actor}/{costume}: bad transition or incomplete motion")
        expected = ({"idle","idle2"},{"walk1","walk2","walk3","walk4"},{"heavy_s"},{"kick"})
        if (len(row["frames"]) != 16 or
            any(frame not in expected[i%4] for i, frame in enumerate(row["frames"])) or
            not (out / f"{actor}-{costume}.webp").is_file()):
            raise ValueError(f"{actor}/{costume}: missing live card")
        if (actor,costume) in (("mitsue","default"),("natsuko","miko")):
            wraps = row["visibleOpaqueWrapPixels"]
            if len(wraps)!=16 or any(wraps[:4]) or not all(wraps[-4:]):
                raise ValueError(f"{actor}/{costume}: unintended intact exposure or missing final wraps")

    for name, entries in (("roster", [x for x in keys if x[1] == "default"]),
                          ("field", [x for x in keys if x[1] == "field"]),
                          ("specials", [x for x in keys if x[1] not in ("default", "field")])):
        w, h = 183, 220
        canvas = Image.new("RGB", (w*5, h*((len(entries)+4)//5)), "#29333e")
        draw = ImageDraw.Draw(canvas)
        for i, (actor, costume) in enumerate(entries):
            with Image.open(out / f"{actor}-{costume}.webp") as card:
                # First column/row of each card is the same native idle/front camera.
                portrait = card.crop((0, 27, 225, 283)).resize((w,h-16), Image.Resampling.LANCZOS)
            x, y = i%5*w, i//5*h
            canvas.paste(portrait,(x,y)); draw.text((x+5,y+h-15), f"{actor} / {costume}", fill="white")
        canvas.save(out / f"lineup-{name}.webp", quality=93)
    if args.source:
        for stage in ("intact", "torn", "shredded"):
            source = Image.open(args.source / f"combat-{stage}-heavy_s.png").convert("RGB")
            # The fixed game canvas begins below a 51px toolbar; nine page pixels follow it.
            if source.size != (800,760):
                raise ValueError(f"{stage}: unexpected reference viewport")
            source = source.crop((0,51,800,751))
            game = Image.open(out / f"mitsue-reference-heavy-{stage}.webp").convert("RGB")
            if stage=="intact":
                stats={"description":"Median silhouette width in pixels across seven rows on the 800x700 matched fist pose. Full actor, including arms and hair; not garment-to-body clearance.",
                       "source":outline_spans(source),"game":outline_spans(game)}
                (out/"mitsue-silhouette.json").write_text(json.dumps(stats,indent=2)+"\n")
            sheet = Image.new("RGB", (1200, 552), "#1f272d")
            draw = ImageDraw.Draw(sheet)
            for i, (im, label) in enumerate(((source, "v41 original"), (game, "Live body and clothing, matched camera and pose"))):
                sheet.paste(im.resize((600,525),Image.Resampling.LANCZOS),(i*600,27))
                draw.text((i*600+8,8), f"{stage.title()} · {label}", fill="white")
            filename = "mitsue-source-and-game" if stage=="intact" else f"mitsue-compare-{stage}"
            sheet.save(out / (filename+".webp"),quality=94)
    previous_miko = out / "miko-prior-live-card.webp"
    if args.previous_miko and args.previous_miko.resolve() != previous_miko.resolve():
        shutil.copyfile(args.previous_miko, previous_miko)
    if previous_miko.is_file():
        sheet = Image.new("RGB",(590,349),"#1f272d")
        for i,(fp,label) in enumerate(((previous_miko,"Earlier game fit"),(out/"natsuko-miko.webp","Gathered sleeves / tucked back panel"))):
            with Image.open(fp) as card:
                w=card.width//4; h=216 if w==198 else 256
                image=ImageOps.contain(card.crop((3*w,27,4*w,27+h)),(295,320),Image.Resampling.LANCZOS)
                sheet.paste(image,(i*295+(295-image.width)//2,29+(320-image.height)//2))
                ImageDraw.Draw(sheet).text((i*295+8,8),label,fill="white")
        sheet.save(out/"miko-rear-before-after.webp",quality=95)
    print(f"Verified {len(result)} outfits, {len(set(x[0] for x in keys))} fighters, "
          f"{20*len(result)} match/camera samples. All captured inputs match the working tree.")


if __name__ == "__main__":
    main()
