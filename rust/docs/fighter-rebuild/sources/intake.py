"""Read-only cast source intake; Python/Pillow, no Blender or game writes."""
import argparse
from collections import Counter
import csv
from hashlib import file_digest
from io import BytesIO
import json
from pathlib import Path, PurePosixPath
import re
import struct
from typing import Any

from PIL import Image, ImageDraw, ImageFont, ImageOps

HERE = Path(__file__).resolve().parent
REBUILD = HERE.parent
SHOWDOWN = HERE.parents[3]
DEFAULT_TRAVELER = Path.home() / '.copilot/repos/copilot-worktrees/Traveler/akodoreign-laughing-chainsaw'
PROJECT = '_tools/rpgcobo-tool/project'
HUMAN = '_art/sources/human3d'
NPC = ['iuchiban', 'crab-commander', 'norie', 'old-woman', 'kenta', 'tournament-officials', 'jama-suru']


def require(cond, msg):
    if not cond:
        raise ValueError(msg)


def safe(root, rel):
    path = PurePosixPath(rel)
    p = (root / path).resolve()
    require(not path.is_absolute() and '..' not in path.parts and ':' not in rel and '\\' not in rel and p.is_relative_to(root), rel)
    return p


def read(p):
    return p.read_text(encoding='utf-8-sig')


def write_or_check(p, blob, verify):
    p = p.resolve()
    require(p.is_relative_to(HERE) or (p.is_relative_to(REBUILD) and p.name == 'BACKPORT.md'), f'Output outside scope: {p}')
    if not verify:
        p.parent.mkdir(parents=True, exist_ok=True)
        if not p.is_file() or p.read_bytes() != blob:
            p.write_bytes(blob)
    require(p.is_file() and p.read_bytes() == blob, f'Missing or stale {p}')


def glb_skin_names(p):
    with p.open('rb') as f:
        tag, version, _total = struct.unpack('<4sII', f.read(12))
        n, kind = struct.unpack('<I4s', f.read(8))
        require(tag == b'glTF' and version == 2 and kind == b'JSON', f'GLB header: {p}')
        g = json.loads(f.read(n))
    return [[g['nodes'][i]['name'] for i in skin['joints']] for skin in g.get('skins', [])]


def image_bytes(im):
    bio = BytesIO()
    im.save(bio, 'PNG', compress_level=6)
    return bio.getvalue()


def board(items, heading, is_sprite):
    cols, w, h = 6, 220, 204
    canvas = Image.new('RGB', (cols*w, 47 + ((len(items)+cols-1)//cols)*h), '#192131')
    dr = ImageDraw.Draw(canvas)
    title = ImageFont.load_default(size=22)
    label_font = ImageFont.load_default(size=15)
    foot = ImageFont.load_default(size=13)
    dr.text((16, 10), heading, font=title, fill='#F8F2E8')
    for i, (name, caption, p, rect) in enumerate(items):
        x, y = i % cols * w, 47 + i // cols * h
        dr.rectangle((x+4, y+3, x+w-5, y+h-5), fill='#293448')
        dr.text((x+9, y+9), name, font=label_font, fill='#FFFFFF')
        if p:
            with Image.open(p) as raw:
                im = raw.crop(rect).convert('RGBA') if rect else raw.convert('RGBA')
                if rect:
                    bbox = im.getchannel('A').getbbox()
                    require(bbox is not None, f'Empty sprite cell: {p} {rect}')
                    im = im.crop(bbox)
                im = ImageOps.contain(im, (w-22, 142), Image.Resampling.NEAREST if is_sprite else Image.Resampling.LANCZOS)
                canvas.paste(im, (x+(w-im.width)//2, y+31+(142-im.height)//2), im)
        else:
            dr.text((x+14, y+88), 'NO EXACT IMAGE', font=label_font, fill='#F4C185')
        dr.text((x+9, y+177), caption, font=foot, fill='#D6DFEA')
    return image_bytes(canvas)


def compact_showdown_board(panels):
    width, ph, gutter = 1200, 675, 30
    im = Image.new('RGB', (width, len(panels)*(ph+gutter)), '#192131')
    d = ImageDraw.Draw(im)
    font = ImageFont.load_default(size=16)
    for i, p in enumerate(panels):
        y = i*(ph+gutter)
        d.text((12,y+6), 'Showdown reference only · ' + p.name, fill='white', font=font)
        with Image.open(p) as source:
            tile = ImageOps.contain(source.convert('RGB'), (width, ph), Image.Resampling.LANCZOS)
            im.paste(tile, ((width-tile.width)//2,y+gutter))
    return image_bytes(im)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--traveler', type=Path, default=DEFAULT_TRAVELER)
    cli.add_argument('--verify', action='store_true')
    o = cli.parse_args()
    roots = {'S': SHOWDOWN, 'T': o.traveler.resolve()}
    manifest = {}

    def src(repo, rel, role):
        token = f'{repo}:{rel}'
        p = safe(roots[repo], rel)
        require(p.is_file(), f'Missing source: {token}')
        if token not in manifest:
            with p.open('rb') as f:
                digest = file_digest(f, 'sha256').hexdigest()
            manifest[token] = {'sha256': digest, 'bytes': p.stat().st_size, 'roles': []}
        if role not in manifest[token]['roles']:
            manifest[token]['roles'].append(role)
        return token

    def path(token):
        repo, rel = token.split(':', 1)
        return safe(roots[repo], rel)

    def data(repo, rel, role):
        return json.loads(read(path(src(repo, rel, role))))

    spec = json.loads(read(HERE/'cast-inputs.json'))
    sroster = src('S', 'js/roster.js', 'roster identity and weapons')
    rt = read(path(sroster))
    names = dict(re.findall(r"^    id: '([a-z]+)', name: '([^']+)', title:", rt, re.M))
    fighters = [r['id'] for r in spec if r.get('data')]
    require(fighters == list(names), 'Roster order or ID drift')
    require([r['id'] for r in spec if not r.get('data')] == NPC, 'Story register drift')
    receipt = data('S', 'art/True3d/roster-receipt.json', 'installed comparison receipt')
    installed = {r['id']: r for r in receipt['fighters']}
    wardrobe = data('S','art/True3d/wardrobe/catalog.json','Showdown preview wardrobe (not Traveler unlocks)')['fighters']
    require(set(wardrobe) == set(fighters), 'Showdown wardrobe catalog mismatch')
    for f in ['AGENTS.md','rust/docs/fighter-rebuild/README.md','rust/docs/briefs/2026-12-11-codex-model-test-prompt.md','art/True3d/HEIGHTS.md','art/True3d/Clothing.md','art/True3d/Weapons.md','art/True3d/Special-outfits.md','art/True3d/wardrobe/README.md','art/True3d/bosses/iuchiban/PROVENANCE.md','rust/docs/story-mode/00-overview.md','rust/docs/story-mode/02-iuchiban.md','rust/docs/story-mode/03-lore-reference.md','js/anim/local-motions-pack/manifest.json','rust/crates/scene/src/mixamo.rs','rust/crates/anim/src/library.rs','tools/motion-bake/README.md']:
        src('S',f,'shared reference')
    for name in ['02-travelers.md','03-crossroads-and-finale.md','04-supporting-cast-and-hireables.md','05-chapter-outlines.md']:
        src('T',f'docs/story/{name}','Traveler identity or crossover story')
    for f in ['HANDOFF.md','runtime-rig-coverage.md','cloth-layering.md','joint_guides.json','body_fits.json','portrait_fits.json','skin_tones.json','cast-head-catalog.json','cast-head-progress.csv','cast-head-holds.csv','shared-rig-reference.png','yosai-rigging-notes.md','shared_male_source.glb','shared_female_source.glb']:
        src('T',f'{HUMAN}/{f}','cross-check/fit evidence, never a Showdown donor authorization')
    for p in sorted((roots['S']/'art/True3d').glob('Showdown-4K-*.png')):
        src('S',p.relative_to(roots['S']).as_posix(),'existing review board; not a source render generated by this intake')
    A,W,P,E,I = [data('T',f'{PROJECT}/data/{k}.json',f'Traveler {k} table') for k in ('armor','weapon','player','enemy','item')]
    all_items = A|W|I
    tailor = data('T',f'{PROJECT}/resource/native_tailoring/index.json','native fitted outfit & headwear routes')
    human = data('T',f'{PROJECT}/resource/native_human/index.json','native actor, face and foe routes')
    gear = data('T',f'{PROJECT}/resource/native_gear/gear.json','gear body/head/mask/cape and palettes')
    weapons = data('T',f'{PROJECT}/resource/native_weapons/weapons.json','item weapon family mapping')
    pics = data('T',f'{PROJECT}/resource/enemy_pic.json','physical sprite sheet grid and idle records')
    progress = {r['actor']:r for r in csv.DictReader(read(roots['T']/HUMAN/'cast-head-progress.csv').splitlines())}
    live_joints = {}
    actors, face_tiles, dressed_tiles = [], [], []

    def bust(key, role):
        token=src('T',f'{PROJECT}/resource/bust/{key}/neutral.png', role)
        src('T',f'{PROJECT}/resource/bust/{key}/faces.json', 'portrait expression catalog')
        return token

    def sprite(ep, role):
        rec=pics[ep]
        file=src('T',PROJECT+rec['pic3d'],role)
        cols,rows=rec['aniuv']
        st=next(x for x in rec['animap'] if x['id']=='stand')
        n=st['st'] + min(2,st['en']-st['st']-1)
        with Image.open(path(file)) as im:
            require(im.width%cols==0 and im.height%rows==0, f'{ep} invalid sprite grid')
            fw,fh=im.width//cols,im.height//rows
        x,y=n%cols*fw,n//cols*fh
        return {'ep':ep,'source':file,'grid':[cols,rows],'stand_cell_zero_based':n,'crop_px':[x,y,x+fw,y+fh]}

    def actor_assets(key):
        if not key:
            return []
        short=key.split('_',1)[-1]
        root=roots['T']/HUMAN
        candidates=set(root.glob(f'{key}*')) | set((root/'cast_heads').glob(f'{key}*')) | set((root/'wardrobe').glob(f'{short}*')) | set((root/'reframed_heads').glob(f'{key}*'))
        return [src('T', p.relative_to(roots['T']).as_posix(),'historical human3d evidence; approval not inferred') for p in sorted(candidates) if p.is_file()]

    for r in spec:
        aid, key, code = r['id'], r.get('actor'), r.get('data')
        name = r.get('name') or names[aid]
        source = (P|E).get(code,{})
        ep = source.get('mdlid') or r.get('ep')
        story = r.get('story') or (f'fighters/{aid}.md' if code and code.startswith('P') else '00-overview.md')
        st = src('S',f'rust/docs/story-mode/{story}','Showdown narrative')
        if story.startswith('fighters/'):
            src('S',f'rust/crates/story/src/content/{Path(story).stem}.rs','compiled story scene data')
        a: dict[str, Any] = {'id':aid,'name':name,'story':st,'traveler_data_id':code,'traveler_actor':key,'ep':ep,'other_known_ep_aliases':r.get('aliases',[]),'authoring_note':r['note']}
        if aid in fighters:
            a['showdown_portrait']=src('S',f'assets/busts/{aid}/neutral.png','Showdown likeness comparator')
            a['showdown_anatomy']=[src('S',f'art/True3d/{aid}/{f}','anatomy only; wraps are not costume') for f in ['reference-front.png','reference-queue-square.png']]
            a['showdown_wardrobe']=[{k:v for k,v in outfit.items() if k in ('id','file','name','status','sha256')} for outfit in wardrobe[aid]]
            for w in a['showdown_wardrobe']:
                require(safe(roots['S'],w['file']).is_file(),f"Missing Showdown wardrobe baseline {w['file']}")
        if aid in installed or aid == 'iuchiban':
            rel=installed[aid]['file'] if aid in installed else 'bosses/iuchiban/true-form.glb'
            a['showdown_installed']=src('S',f'art/True3d/{rel}','installed comparison only; not a modeling input')
            skin_names=glb_skin_names(path(a['showdown_installed']))
            a['showdown_skin_counts']=[len(joints) for joints in skin_names]
            live_joints[aid]=a['showdown_skin_counts']
            if aid in fighters:
                rec=data('S',f'js/anim/local-motions-pack/fighting-idle/{aid}.json','sample existing bake, not full QA')
                quat={t['name'].removesuffix('.quaternion') for t in rec['clip']['tracks'] if t['type']=='quaternion'}
                pos={t['name'] for t in rec['clip']['tracks'] if t['type']=='vector'}
                joints={j.removeprefix('mixamorig:') for skin in skin_names for j in skin}
                target=rec['targetSha256']
                audit={'rotation_track_count':len(quat),'vector_tracks':sorted(pos),'untracked_skin_nodes':sorted(joints-quat),
                       'tracks_not_on_skin':sorted(quat-joints),'targetSha256':target,
                       'target_relation':'current' if target==manifest[a['showdown_installed']]['sha256'] else ('previous' if target==installed[aid].get('previous_glb_sha256') else 'other')}
                a['fighting_idle_sample']=audit
        if key:
            a['native_actor']=human[key]
            a['native_default']=tailor['defaults'][key]
            a['clan_palette']=gear.get('palettes',{}).get(key)
            a['face_status']=progress.get(key,{}).get('state')
            a['native_fits']={t:{k.split(':',1)[1]:v for k,v in tailor[t].items() if k.startswith(key+':')} for t in ['wearerBodyFits','headFits','maskFits']}
            a['human3d_files']=actor_assets(key)
        if ep in human:
            a['native_battle_actor']=human[ep]
            a['native_battle_default']=tailor['defaults'][ep]
        if aid in ['norie','old-woman']:
            a['portrait_scope']='exact identity' if aid=='norie' else 'generic role/name match only'
        elif aid in fighters:
            a['portrait_scope']='exact identity'
        else:
            a['portrait_scope']='no exact image'
        if r.get('portrait'):
            a['traveler_portrait']=bust(r['portrait'],a['portrait_scope'])
            a['traveler_dressed']=sprite(ep,'dressed Traveler sprite, not proof of equipped variant')
            label='Traveler · role match' if aid=='old-woman' else 'Traveler · exact identity'
            face_tiles.append((aid,label,path(a['traveler_portrait']),None))
            sd=a['traveler_dressed']
            # The four generic boss sheets are gray runtime placeholders, not costume artwork.
            placeholder=bool(re.search(r'/boss_(?:yasurugi|akuro|chihaya|katsuo)\.png$',sd['source']))
            if placeholder:
                sd['status']='placeholder, excluded from board'
            else:
                dressed_tiles.append((aid,sd['ep']+' · Traveler idle cell',path(sd['source']),tuple(sd['crop_px'])))
            # The battle and story field aliases can use different sheets and silhouettes.
            if code and code.startswith('E'):
                matches=[k for k,v in pics.items() if isinstance(v,dict) and v.get('pic3d','').endswith('/'+key+'.png') and k!=ep]
                if matches:
                    sd=sprite(matches[0],'Traveler boss field-side sprite, not battle outfit')
                    a['traveler_field_dressed']=sd
                    if sd['source']!=a['traveler_dressed']['source']:
                        dressed_tiles.append((aid+' / field',sd['ep']+' · Traveler field cell',path(sd['source']),tuple(sd['crop_px'])))
        elif aid == 'iuchiban':
            face_tiles.append((aid,'Use story; no bust',None,None))
            dressed_tiles.append((aid,'Installed GLB only; no 2D costume',None,None))
        if r.get('variants'):
            a['role_variants']=[]
            for ix, v in enumerate(r['variants']):
                b=bust(v['portrait'],'non-identity role/age/dress analogue')
                sd=sprite(v['ep'],'non-identity role/age/dress analogue')
                a['role_variants'].append({'label':v['name'],'portrait':b,'sprite':sd,
                                           'analog_actor':v['actor'],'analog_default':tailor['defaults'][v['actor']]})
                label=aid if len(r['variants'])==1 else f'{aid} {ix+1}'
                face_tiles.append((label,'Traveler · analogue, not identity',path(b),None))
                dressed_tiles.append((label,sd['ep']+' · dressed analogue',path(sd['source']),tuple(sd['crop_px'])))
        a['starting_equipment']=[{'item':v,'name':all_items[v]['name'],'slot_index':ix,'weapon':weapons['items'].get(v)} for ix,v in enumerate(source.get('equips',[])) if v]
        a['linked_items']={item:{k:all_items[item][k] for k in ('name','desc') if k in all_items[item]} for item in r.get('extra',[])}
        if code and code.startswith('P'):
            a['unconfirmed_type_eligible_shared_body_items']=[{'item':i,'name':A[i]['name']} for i,kind in gear['items'].items() if kind=='body' and i not in ('A209','A210') and source['eqtypebits'] & (1<<A[i]['eqtype'])]
        if aid=='mitsue':
            a['exclusive_costume_bindings']=tailor['costumes']
            a['costume_head_bindings']=tailor.get('costumeHeads',{})
            a['costume_accessory_bindings']=tailor.get('costumeAccessories',{})
        if aid=='kenta':
            require(not a.get('showdown_anatomy') and not a.get('traveler_dressed') and len(r['variants'])==1 and r['variants'][0]['actor']=='side_crabboy','Unsafe Kenta input')
        if aid=='natsuko':
            a['human3d_files'] += [src('T',f'{HUMAN}/hiruma-miko-ceremonial/{p}','A209 fitted ceremony evidence') for p in ['garment-receipt.json','release.json','ribbon-receipt.json','sleeve-layer-proof.json']]
        if aid=='yosai':
            a['human3d_files'] += [src('T',f'{HUMAN}/yosai-rigging-notes.md','Yosai head, neckline and boots evidence')]
        actors.append(a)

    twin=tuple([len(skin) for skin in glb_skin_names(roots['T']/HUMAN/f'shared_{kind}_source.glb')] for kind in ['male','female'])
    # The portable sculpt sources are not necessarily skinned; the runtime guide is the rig authority.
    hguide=data('T',f'{HUMAN}/joint_guides.json','Traveler joint guide count')
    tj=len(hguide['joints'])
    require(tj==50, f'Traveler guide count drift: {tj}')
    result={'schema':1,'roots':{'S':'Showdown repository root','T':'Traveler read-only checkout root'},
            'counts':{'fighters':len(fighters),'story_ids':len(NPC),'actor_ids':len(actors),'source_files':len(manifest)},
            'rig_evidence':{'showdown_live_glb_skins':live_joints,'traveler_joint_guide_count':tj,'traveler_sculpt_glb_skin_counts':twin},
            'files':manifest,'actors':actors}
    write_or_check(HERE/'source-manifest.json',(json.dumps(result,indent=2,ensure_ascii=False,sort_keys=True)+'\n').encode(),o.verify)
    write_or_check(HERE/'portraits.png',board(face_tiles,'Traveler likeness references · neutral art, not modeled heads',False),o.verify)
    write_or_check(HERE/'dressed-costumes.png',board(dressed_tiles,'Traveler dressed sprite cells · runtime sprites, not wardrobe fit approval',True),o.verify)
    boards=[safe(roots['S'],f'art/True3d/Showdown-4K-{n}.png') for n in ['outfits-front','Shosuro-costumes','stage-outfits']]
    write_or_check(HERE/'showdown-dressed.png',compact_showdown_board(boards),o.verify)
    for a in actors:
        import_count=', '.join(str(x) for x in a.get('showdown_skin_counts',[])) or 'no exact installed actor witness'
        equipment=', '.join(f"`{v['item']}` {v['name']}" for v in a['starting_equipment']) or 'no confirmed player starter route'
        rows=[f"# Back-port draft: {a['name']}",'', '**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**','',
              f"- Story: `{a['story']}`. Traveler actor: `{a['traveler_actor'] or 'no exact binding'}`; game row `{a['traveler_data_id'] or 'none'}`; appearance `{a['ep'] or 'none'}`.",
              f"- Likeness: `{a.get('traveler_portrait','no exact Traveler portrait')}` ({a['portrait_scope']}); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).",
              f"- Starter equipment: {equipment}. Traveler fitted mesh: `{a.get('native_default',{}).get('mesh','unconfirmed')}`; battle fit: `{a.get('native_battle_default',{}).get('mesh','unconfirmed/not applicable')}`.",
              f"- Showdown current GLB skin joint count(s): {import_count}. Traveler's guide has {tj}; do not copy vertex weights or bind transforms by matching numeric index.",'',
              a['authoring_note'],'','Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.','']
        if a.get('role_variants'):
            rows.insert(6, '- Role-only board variants: '+ '; '.join(f"{v['label']} (`{v['portrait']}`, `{v['sprite']['ep']}`)" for v in a['role_variants'])+'.')
        write_or_check(REBUILD/a['id']/'BACKPORT.md','\n'.join(rows).encode(),o.verify)
    print(f'{len(actors)} BACKPORT drafts; {len(manifest)} hashed files; {len(face_tiles)} portrait tiles and {len(dressed_tiles)} dressed tiles; skin counts {dict(Counter(tuple(x) for x in live_joints.values()))}; Traveler {tj}')


if __name__=='__main__':
    main()
