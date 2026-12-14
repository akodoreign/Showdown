"""Build/check supplied-art location plates; CPU-only, no network or video submission."""

import argparse
from collections import Counter
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path, PurePosixPath
import re
import runpy


from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter, ImageFont, ImageOps

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
DEFAULT_TRAVELER = Path.home() / '.copilot/repos/copilot-worktrees/Traveler/akodoreign-laughing-chainsaw'
SIZE = (1280, 704)
NEGATIVE = (
    'shortcut, new characters, new objects, changed composition, warped geometry, temporal drift, '
    'jump cut, flicker, exposure pumping, subtitles, legible text, watermark, logo, modern objects, '
    'photorealism, gore, blood, compression artifacts'
)
SCENES = ('prologue', 'beat1', 'beat2', 'reveal', 'ending')
SRC = REPO / 'rust/crates/story/src'
DOC = REPO / 'rust/docs/story-mode'
SCENE_RE = re.compile(
    r'\bscene\(\s*"([a-z]+\.[a-z0-9]+)",\s*SceneKind::\w+,\s*'
    r'Some\((?:"([a-z_]+)"|(crate::content::BOSS_STAGE))\),\s*'
    r'Some\("((?:[^"\\]|\\.)+)"\)', re.S
)


def check(condition, message):
    if not condition:
        raise ValueError(message)


def read_json(path):
    return json.loads(path.read_text(encoding='utf-8-sig'))


def json_bytes(value):
    return (json.dumps(value, ensure_ascii=False, indent=2) + '\n').encode('utf-8')


def parse_live_scene_data(mapping):
    """Fail closed if Rust scene declarations, story chapter docs or talk IDs drift."""
    mod = (SRC / 'content/mod.rs').read_text(encoding='utf-8')
    match_stage = re.search(r'pub const MATCH_STAGE: &str = "([a-z_]+)";', mod)[1]
    boss_stage = re.search(r'pub const BOSS_STAGE: &str = "([a-z_]+)";', mod)[1]
    cast = set(re.findall(r'^mod ([a-z]+);$', mod, re.M))
    check(cast == set(mapping['chapters']), 'Runtime cast does not match scene coverage')
    check(cast == {x.stem for x in (DOC / 'fighters').glob('*.md')}, 'Story chapter docs drift')
    rows = []
    for char in sorted(cast):
        path = SRC / 'content' / f'{char}.rs'
        text = path.read_text(encoding='utf-8')
        parsed = list(SCENE_RE.finditer(text))
        check([m[1] for m in parsed] == [f'{char}.{k}' for k in SCENES], f'Changed runtime scenes: {char}')
        check(set(mapping['chapters'][char]) == set(SCENES), f'Changed mapped keys: {char}')
        for m in parsed:
            key = m[1].split('.')[1]
            rows.append({
                'scene': m[1],
                'rust': path.relative_to(REPO).as_posix(),
                'line': text.count('\n', 0, m.start()) + 1,
                'live_stage': m[2] or boss_stage,
                'live_location_note': m[4].replace(r'\"', '"'),
                'plate_ids': mapping['chapters'][char][key],
            })
    talk_text = (SRC / 'talks.rs').read_text(encoding='utf-8')
    talks = set(re.findall(r'^\s*id: "(P\d+)",', talk_text, re.M))
    pairs = {k: [a, b] for k, a, b in re.findall(r'id: "(P\d+)",\s*pair: \["(\w+)", "(\w+)"\]', talk_text)}
    check(set(pairs) == talks, 'Talk pair metadata drift')
    doc_talks = set(re.findall(r'^### (P\d+)\b', (DOC / '01-bracket-and-match-talks.md').read_text(encoding='utf-8'), re.M))
    assigned_talks = [talk for group in mapping['talks'].values() for talk in group]
    check(talks == doc_talks == set(assigned_talks) and len(talks) == len(assigned_talks), 'Talk coverage mismatch')
    check(set(mapping['optional']) - {'traveler_handoff_mentioned_not_visited'} == {
        shot['name'] for shot in read_json(SRC.parent / 'data/wan_shots.json')['shots']
    }, 'Existing lore-shot mapping drift')
    return {'match_stage': match_stage, 'boss_stage': boss_stage, 'runtime_chapter_scenes': rows,
            'runtime_talk_ids': sorted(talks, key=lambda t: int(t[1:])), 'talk_pairs': pairs}


def safe_path(root, rel):
    path = PurePosixPath(rel)
    check(not path.is_absolute() and '..' not in path.parts and ':' not in rel and '\\' not in rel, f'Unsafe path: {rel}')
    target = (root / path).resolve()
    check(target.is_relative_to(root.resolve()), f'Path escapes source root: {rel}')
    return target


def png_bytes(image):
    result = BytesIO()
    image.save(result, 'PNG', compress_level=3)
    return result.getvalue()


def create_plate(source, entry):
    with Image.open(source) as image:
        src_size = image.size
        if entry.get('crop') is None and not entry.get('rgb_grade') and image.format == 'PNG' and image.mode == 'RGB' and image.size == SIZE:
            image.verify()
            return source.read_bytes(), {'method': 'exact_png_copy', 'source_size': src_size}
        window = entry.get('crop', [0, 0, 1, 1])
        check(0 <= window[0] < window[2] <= 1 and 0 <= window[1] < window[3] <= 1, f'Invalid crop: {source}')
        rect = tuple(round(v * src_size[i % 2]) for i, v in enumerate(window))
        crop = ImageOps.exif_transpose(image).crop(rect).convert('RGB')
        plate = ImageOps.fit(crop, SIZE, method=Image.Resampling.LANCZOS)
        grade = entry.get('rgb_grade')
        if grade:
            plate = plate.point([max(0, min(255, round(v * factor))) for factor in grade for v in range(256)])
        return png_bytes(plate), {'method': 'crop_fit_rgb', 'source_size': src_size, 'source_window_px': rect,
                                  'resample': 'Lanczos', 'rgb_grade': grade}


def digest(data):
    return sha256(data).hexdigest()


def dress_set(plate, prop, key):
    """Editorial props only. No figure layers. Keep the door into/out of the vision visible."""
    room = Image.open(BytesIO(plate)).convert('RGBA')
    with Image.open(prop) as im:
        obj = im.convert('RGB')
    r, g, b = obj.split()
    alpha = ImageChops.darker(ImageChops.darker(r, g), b).point(lambda v: max(0, min(255, (244-v)*16)))
    mirrors = key == 'hall_of_mirrors'
    if mirrors:
        glass = ImageOps.mirror(ImageOps.fit(room.crop((240,160,600,560)).convert('RGB'), (292,325)))
        panel = (242,56,534,381)
        glass = Image.blend(obj.crop(panel), glass, .55)
        m = Image.new('L', glass.size); ImageDraw.Draw(m).ellipse((3,2,288,322), fill=255)
        obj.paste(glass, panel, m.filter(ImageFilter.GaussianBlur(1)))
    else:
        ImageDraw.Draw(alpha).ellipse((181,277,295,441),fill=255)  # protect the light ivory face
    obj = ImageEnhance.Color(obj).enhance(.66)
    obj = obj.point([min(255,round(v*f)) for f in ((.86,.84,.94) if mirrors else (.72,.60,.55)) for v in range(256)])
    obj.putalpha(alpha.filter(ImageFilter.MinFilter(3)))
    obj = obj.crop(obj.getbbox())
    places = ([(520,383,77,148),(760,383,77,148),(370,442,127,242),(910,442,127,242),(128,613,230,448),(1152,613,230,448)] if mirrors else [(1088,433,267,219),(779,526,360,295),(190,663,513,420)])
    for x, foot, w, h in places:
        spr = obj.resize((w,h), Image.Resampling.LANCZOS)
        if mirrors and x>640: spr = ImageOps.mirror(spr)
        shadow = Image.new('RGBA', SIZE); ImageDraw.Draw(shadow).ellipse((x-w*.48,foot-h*.03,x+w*.50,foot+h*.015),fill=(14,11,18,120))
        room.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(5)))
        room.alpha_composite(spr, (x-w//2,foot-h))
    return png_bytes(room.convert('RGB'))


def readback_or_write(target, data, verify):
    if not verify:
        target.parent.mkdir(parents=True, exist_ok=True)
        if not target.exists() or target.read_bytes() != data:
            target.write_bytes(data)
    check(target.is_file() and target.read_bytes() == data, f'Stale/missing output: {target}')


def make_board(rows, original=False):
    columns, tw, th, lh = 4, 320, 176, 31
    canvas = Image.new('RGB', (columns * tw, ((len(rows) + columns - 1) // columns) * (th + lh)), '#141B26')
    font = ImageFont.load_default(size=16)
    draw = ImageDraw.Draw(canvas)
    for i, (entry, plate) in enumerate(rows):
        x, y = (i % columns) * tw, (i // columns) * (th + lh)
        with Image.open(plate) as image:
            tile = ImageOps.contain(image, (tw - 8, th - 5), Image.Resampling.LANCZOS)
            tx = x + (tw-tile.width)//2; ty = y + (th-tile.height)//2
            canvas.paste(tile, (tx,ty))
            if original:
                l,t,r,b = entry.get('crop',[0,0,1,1]); w=(r-l)*image.width; h=(b-t)*image.height
                fw=min(w,h*SIZE[0]/SIZE[1]); fh=fw*SIZE[1]/SIZE[0]
                cx=(l+r)/2; cy=(t+b)/2; dx=fw/(2*image.width); dy=fh/(2*image.height)
                draw.rectangle((tx+tile.width*(cx-dx),ty+tile.height*(cy-dy),tx+tile.width*(cx+dx)-1,ty+tile.height*(cy+dy)-1),outline='#69efda')
        text = f'{entry["id"]} · {entry["status"]}'
        draw.text((x + 7, y + th + 4), text, fill='#F2F6FA', font=font)
    buffer = BytesIO()
    canvas.save(buffer, 'JPEG', quality=91, subsampling=0)
    return buffer.getvalue()


def check_graph(renderer, shots):
    check(renderer.is_file(), f'Wan batch renderer not found: {renderer}')
    # Loads function definitions with __main__ disabled. build_graph performs no I/O.
    make_graph = runpy.run_path(str(renderer), run_name='offline_wan_contract')['build_graph']
    for shot in shots:
        graph = make_graph(shot, Path(shot['image']).name)
        check(graph['7']['inputs']['start_image'] == ['12', 0], shot['name'] + ' missing I2V link')
        check(graph['12']['inputs']['image'] == Path(shot['image']).name, shot['name'] + ' LoadImage drift')
        check([graph['7']['inputs'][k] for k in ('width', 'height', 'length')] == [*SIZE, shot['length']], shot['name'] + ' shape drift')
        check(graph['5']['inputs']['text'] == shot['prompt'] and graph['6']['inputs']['text'] == shot['negative'], shot['name'] + ' prompt drift')
        check('shortcut' in shot['negative'].split(', ') and all(graph['8']['inputs'][key] == [node, 0] for key, node in [('positive','5'), ('negative','6'), ('latent_image','7')]), shot['name'] + ' sampler conditioning drift')
        check(graph['8']['inputs']['seed'] == shot['seed'] and graph['10']['inputs']['fps'] == 24, shot['name'] + ' temporal drift')
        check(graph['11']['inputs']['filename_prefix'] == f'wan-batch/{shot["name"]}', shot['name'] + ' prefix drift')


def make_readme(design, mapping, evidence):
    labels = {e['id']: e['label'] for e in design}
    def link(key):
        return f'[{labels[key]}](plates/est_{key}.png)'
    def seq(keys):
        return ' → '.join(map(link, keys))
    out = ['# Story location establishing plates', '',
           'Start frames for optional background loops, **not rendered clips or runtime assets**. Open [board 1](board-1.jpg) and [board 2](board-2.jpg) for the whole set. A location has one `est_` shot even when several chapters return there.', '',
           '## Chapter playback map', '',
           'Read each row left to right. Arrows inside a cell are physical moves within that scene, not automatic timed cuts. Chapter links open the script; plate links open the exact start frame. [Runtime coverage](runtime-coverage.json) records the Rust declaration and current fallback stage separately from the intended location.', '',
           '| Chapter | Prologue | After QF | After SF | Reveal | Ending (in order) |', '|---|---|---|---|---|---|']
    for char, chapter in mapping['chapters'].items():
        out.append('| ' + ' | '.join([f'[{char.title()}](../../../rust/docs/story-mode/fighters/{char}.md)'] + [seq(chapter[k]) for k in SCENES]) + ' |')
    out += ['', 'When the script names attendants but no room (Haruki beat 2, Rensei beat 2, Sayo beats 1–2, Tamotsu beat 2), the under-stands corridor is an editorial choice. The personal endings start at the Tomb; only cut back to the arena for the scripted boon, bow, or departure. Mitsue returns to the arena **at dawn**: the night plate identifies the venue but is not a dawn light match. Keep live staging for that cut. Her final stop is the **road north**, not the Furnace.', '',
            '## Match talks and shared scenes', '',
            'All talks occur in the same tournament arena, not the home locations mentioned by the speakers. Reuse one background for both orders, win lines, continues and meanwhile cutaways. Return to live camera coverage before the fighters speak; stop the plate before ROUND 1. Unwritten pairs use the same arena and only the winner’s roster line. [Bracket, talk variants and cutaway order](../../../rust/docs/story-mode/01-bracket-and-match-talks.md).', '',
            '| Talk | Pair | Location |', '|---|---|---|']
    for place, talks in mapping['talks'].items():
        for talk in talks:
            pair = ' × '.join(c.title() for c in evidence['talk_pairs'][talk])
            out.append(f'| {talk} | {pair} | {link(place)} |')
    out += ['', '| Shared cue | Background order |', '|---|---|']
    for cue, places in mapping['shared'].items():
        out.append(f"| {cue.replace('_',' ')} | {seq(places)} |")
    out += ['', 'The bracket UI itself needs no plate. After the final, stay in the arena for the individual reveal line; change to the Tomb on the wall-peel, not on the first line. The boss fight and morph taunts remain live there. The Steppe showcase is an app-only reuse, not an extra chapter.', '',
            '### Optional lore / offscreen references', '',
            'These are setting cross-references to the [lore proposals](../../../rust/crates/story/data/wan_shots.json), not substitutes for the flashback shots. Do not insert the offscreen destination into the true ending.', '']
    for cue, place in mapping['optional'].items():
        out.append(f'- `{cue}` → {link(place)}')
    out += ['', '## Source and shot register', '',
            'Source paths are relative to the named checkout. **Direct** means the painting depicts the venue or named region; **proxy** means an analogue or an approach shot. Neither means art approval. Architecture, geography and time-of-day limitations are recorded below. All backgrounds come from supplied Showdown paintings/start art or Traveler painted map backgrounds; no 3D preview captures. Two plates add supplied object cutouts as noted below. [Source receipt](source-receipt.json): SHA-256 for originals and plates, crop window, grade and output size. [Shot list](shots.json): exact prompts and fixed seeds.', '',
            '| Start plate | Frames | Source | Use and limitation |', '|---|---:|---|---|']
    for e in design:
        key=e['id']; out.append(f"| [est_{key}](plates/est_{key}.png) | {e['frames']} | {e['repo']}: `{e['source']}` | **{e['status']}** — {e['gap']} |")
    out += ['', '## Rebuild, review and playback', '',
            'From the Showdown root, with Python and Pillow. The verifier recomputes against the original paintings and compares without writing. `--traveler PATH` overrides the checkout in `prepare.py`; `--renderer PATH` overrides `C:/AI/wan-batch/render_shots.py`. Only the offline graph builder runs. No ComfyUI connection, GPU test, model load or submission is needed.', '', '```text', 'python -B art/wan/locations/prepare.py --verify', '# To rebuild after editing locations.json or scenes.json:', 'python -B art/wan/locations/prepare.py', '```', '',
            'The Wan batch reads `image` from its **working directory**, not the manifest directory. Keep the Showdown root as CWD and use `art/wan/locations/shots.json`. Render only in a separately authorized slot; pilot the first two shots (Ryoko rooftop and boss Tomb). The complete manifest is an inventory, not a bulk-render recommendation; do not submit held proxies. Use a fresh clip-only output directory so unrelated prefix matches are not skipped.', '',
            'All plates are 1280 × 704 RGB. The planned 97- and 121-frame takes at 24 fps are about four and five seconds. Use a short establishing hold on entry; do not wait for the take to finish before dialogue or hold-to-skip. A regional or exterior proxy should cut to live staging before any indoor action or named clue. Do not replace playable fights, actors, masks, subtitles or sound with these backgrounds.', '',
            'After rendering, inspect actual motion and decoded frame count, then compare the last–first change to the adjacent frames and watch several repeats. If necessary trim to a stable span, blend the tail into the head and resume after the overlapped head frames; reject warped edges, flicker or visible ghosting. Until a clip passes, hold the PNG or retain the existing stage. No video seam, production look, or in-game playback has been approved here.', '']
    out[2] += ' For the .991 release decision, read the [ranked canon audit](CANON-AUDIT.md) before choosing anything to render. Compare the complete original paintings on [source board 1](originals-1.jpg) and [source board 2](originals-2.jpg); outlines show the final crop.'
    out += ['The mask cellar and inner mirror hall also use isolated Traveler display/bronze-mirror props. Their paths and digests are in the `object_cutout` rows of `source-receipt.json`. They are not part of the original environment paintings. Neither the wooden tournament mask chest nor Mitsue’s separate Iron Box appears in any location plate.', '']
    return '\n'.join(out).encode('utf-8')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--traveler', type=Path, default=DEFAULT_TRAVELER, help='read-only Traveler checkout')
    p.add_argument('--renderer', type=Path, default=Path('C:/AI/wan-batch/render_shots.py'))
    p.add_argument('--verify', action='store_true', help='recompute and compare without writing')
    args = p.parse_args()
    design = read_json(HERE / 'locations.json')
    mapping = read_json(HERE / 'scenes.json')
    evidence = parse_live_scene_data(mapping)
    names = [entry['id'] for entry in design]
    check(len(names) == len(set(names)), 'Duplicate location ID')
    canonical = {entry['id'] for entry in design if 'scope' not in entry}
    map_ids = {loc for char in mapping['chapters'].values() for row in char.values() for loc in row}
    map_ids.update(mapping['talks'])
    map_ids.update(loc for row in mapping['shared'].values() for loc in row)
    check(map_ids == canonical, f'Canonical coverage mismatch: {map_ids ^ canonical}')
    check(map_ids | set(mapping['optional'].values()) == set(names), 'Optional coverage mismatch')
    bds, shots, sources, originals = [], [], [], []
    base = {'Showdown': REPO, 'Traveler': args.traveler}
    for i, entry in enumerate(design):
        loc = entry['id']
        check(re.fullmatch(r'[a-z][a-z0-9]*(?:_[a-z0-9]+)*', loc), f'Bad ID: {loc}')
        check(entry['frames'] in (97, 121), f'Bad length: {loc}')
        root_ok = {'Traveler': ('_tools/rpgcobo-tool/project/resource/mapbg/',), 'Showdown': ('art/backdrops/', 'assets/stages/', 'art/setpieces/wan/steppe/')}[entry['repo']]
        check(entry['source'].startswith(root_ok), f'Not a supplied background painting: {loc}')
        source = safe_path(base[entry['repo']], entry['source'])
        rel = f'art/wan/locations/plates/est_{loc}.png'
        target = safe_path(REPO, rel)
        check(target.is_relative_to(HERE), f'Output outside location lane: {target}')
        plate, derive = create_plate(source, entry)
        originals.append((entry,source))
        if 'prop' in entry:
            path = safe_path(base['Traveler'], entry['prop'])
            plate = dress_set(plate, path, loc)
            derive['object_cutout'] = {'repo':'Traveler','path':entry['prop'],'sha256':digest(path.read_bytes())}
        readback_or_write(target, plate, args.verify)
        with Image.open(target) as im:
            check(im.mode == 'RGB' and im.size == SIZE and im.format == 'PNG', f'Invalid plate: {loc}')
            im.verify()
        with Image.open(target) as im:
            check(max(v - u for u, v in im.getextrema()) >= 64, f'Blank/flat plate: {loc}')
        with source.open('rb') as fd:
            source_sha = __import__('hashlib').file_digest(fd, 'sha256').hexdigest()
        sources.append({'id': loc, 'repo': entry['repo'], 'source': entry['source'], 'source_sha256': source_sha,
                        'plate': rel, 'plate_sha256': digest(plate), 'plate_bytes': len(plate), **derive})
        shots.append({'name': f'est_{loc}', 'image': rel, 'width': SIZE[0], 'height': SIZE[1],
                      'seed': 183420101 + 7919 * i, 'length': entry['frames'],
                      'prompt': 'Painterly feudal Japan. Locked camera. ' + entry['motion'], 'negative': NEGATIVE})
        bds.append((entry, target))
    check(len({s['seed'] for s in shots}) == len(shots), 'Duplicate seed')
    check(len({r['plate_sha256'] for r in sources}) == len(sources), 'Duplicate plates')
    check({p.resolve() for p in (HERE / 'plates').glob('*.png')} == {p for _, p in bds}, 'Plate directory mismatch')
    first = (len(bds) + 1) // 2
    for i, rows in enumerate((bds[:first], bds[first:]), 1):
        readback_or_write(HERE / f'board-{i}.jpg', make_board(rows), args.verify)
    for i, rows in enumerate((originals[:first], originals[first:]), 1):
        readback_or_write(HERE / f'originals-{i}.jpg', make_board(rows, original=True), args.verify)
    pilot_ids = ('est_ryoko_rooftops','est_iuchiban_tomb')
    by_name = {s['name']:s for s in shots}
    shots = [by_name[n] for n in pilot_ids] + [s for s in shots if s['name'] not in pilot_ids]
    for name, data in [('shots.json', shots), ('source-receipt.json', sources), ('runtime-coverage.json', evidence)]:
        readback_or_write(HERE / name, json_bytes(data), args.verify)
    check_graph(args.renderer, shots)
    readback_or_write(HERE / 'README.md', make_readme(design, mapping, evidence), args.verify)
    counts = Counter(r['status'] for r in design)
    print(f'{len(evidence["runtime_chapter_scenes"])} runtime scenes + {len(evidence["runtime_talk_ids"])} talks; '
          f'{len(canonical)} canonical + {len(shots)-len(canonical)} supplemental location plates/shot graphs; '
          f'{dict(counts)}; {sum(r["plate_bytes"] for r in sources):,} PNG bytes; 2 plate + 2 original boards')


if __name__ == '__main__':
    main()
