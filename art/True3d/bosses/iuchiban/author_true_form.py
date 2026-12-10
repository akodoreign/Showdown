"""Showdown original art. Run Blender in background with --python-exit-code 1.
blender -b -t 2 --python-exit-code 1 --python author_true_form.py -- OUTPUT.glb
No external art, rigs, or animation inputs. The temporary atlas is not shipped.
"""
import binascii
import math as m
import os
from pathlib import Path
import re
import struct
import sys
import tempfile
import zlib

import bpy  # type: ignore[import-not-found]
from mathutils import Vector  # type: ignore[import-not-found]

TAU = 2 * m.pi
OUT = Path(sys.argv[sys.argv.index('--') + 1]).resolve()
ROOT = Path(__file__).resolve().parents[4]
COLORS = [(40, 32, 53), (63, 25, 47), (102, 45, 63), (146, 104, 62),
          (28, 23, 35), (116, 94, 96), (108, 54, 62), (94, 10, 26),
          (185, 24, 43), (54, 40, 57), (170, 142, 128), (61, 45, 47)]
# The fissure is painted onto the sealed lacquer shell, including secondary splits.
CRACK = [(.52,.96),(.51,.82),(.53,.72),(.47,.59),(.50,.50),(.46,.43),(.48,.31),(.44,.26),(.43,.09)]
BRANCHES = [[(.47,.59),(.41,.55),(.38,.44)], [(.48,.31),(.54,.29),(.56,.22)],
            [(.53,.72),(.57,.76),(.60,.75)]]


def segment_dist(x, y, a, b):
    ax, ay = a
    dx, dy = b[0]-ax, b[1]-ay
    q = min(1, max(0, ((x-ax)*dx+(y-ay)*dy)/(dx*dx+dy*dy)))
    return m.hypot(x-ax-q*dx, y-ay-q*dy)


def atlas(path):
    n = 256
    w, h = 4*n, 3*n
    rows = []
    shapes = [CRACK] + BRANCHES
    for row in range(h):
        y = 1 - ((row % n) + .5) / n
        scan = bytearray([0])
        for col in range(w):
            x = ((col % n) + .5) / n
            tile = row//n*4 + col//n
            rgb = COLORS[tile]
            if tile == 10:
                dist = min(segment_dist(x, y, a, b) for line in shapes for a,b in zip(line,line[1:]))
                core = min(segment_dist(x, y, a, b) for a,b in zip(CRACK,CRACK[1:]))
                val = 16*m.cos((x-.47)*TAU)**4 - 24*(1-y)**2
                rgb = tuple(c + val for c in rgb)
                if dist < .028:
                    a = max(0, 1 - dist/.028)**1.3
                    rgb = tuple(c*(1-a)+r*a for c,r in zip(rgb,(112,18,34)))
                if dist < .006 or core < .009:
                    rgb = (237, 43, 64) if core < .0048 else (166, 22, 42)
            elif tile in (0,1,2,4,9):
                # Woven grain and vertical cloth shading, baked to the shared atlas.
                val = 3*m.cos(x*TAU*8) + 1.6*m.sin(col*2.2)*m.sin(row*2.2)
                val += 2*m.sin(x*TAU*3+y*6)
                rgb = tuple(c+val for c in rgb)
            elif tile in (3,11):
                val = 9*m.cos((x-.5)*TAU)+2*m.sin(y*TAU*23)
                rgb = tuple(c+val for c in rgb)
            scan.extend(max(0,min(255,round(c))) for c in rgb)
        rows.append(scan)
    def chunk(k, b):
        return struct.pack('>I',len(b))+k+b+struct.pack('>I',binascii.crc32(k+b))
    path.write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',w,h,8,2,0,0,0))
                     +chunk(b'IDAT',zlib.compress(b''.join(rows),9))+chunk(b'IEND',b''))


# Work in front-facing Blender coordinates: X is anatomical left, -Y is front, Z is up.
P: dict[str, tuple[float, float, float]] = {'Hips':(0,0,1.04),'Spine':(0,0,1.19),'Spine1':(0,0,1.36),'Spine2':(0,0,1.55),
     'Neck':(0,0,1.78),'Head':(0,0,1.9),'HeadTop_End':(0,0,2.15)}
for side,s in [('Left',1),('Right',-1)]:
    part = {'Shoulder':(.105,0,1.68),'Arm':(.253,0,1.708),'ForeArm':(.584,0,1.70),
            'Hand':(.875,0,1.687),'UpLeg':(.125,0,1.045),'Leg':(.13,-.019,.567),
            'Foot':(.132,.019,.123),'ToeBase':(.132,-.124,.048),'Toe_End':(.132,-.216,.046)}
    for name,p in part.items():
        P[side+name] = (s*p[0],p[1],p[2])
    for j,(finger, y, ln) in enumerate([('Thumb',-.058,.117),('Index',-.031,.127),('Middle',-.006,.138),
                                         ('Ring',.022,.123),('Pinky',.045,.103)]):
        for k in range(4):
            x = (.928 if j == 0 else .974) + k*ln/3
            P[f'{side}Hand{finger}{k+1}'] = (s*x, y- (.075*k/3 if j==0 else 0), 1.687-.012*k/3)
canon = (ROOT/'rust/crates/scene/src/mixamo.rs').read_text()
relations = re.findall(r'\("(\w+)",\s*(?:Some\("(\w+)"\)|None)\)',canon.split('];',1)[0])
assert len(relations) == len(P) == 65 and set(dict(relations)) == P.keys()

bpy.ops.wm.read_factory_settings(use_empty=True)
arm = bpy.data.objects.new('Patron_Rig',bpy.data.armatures.new('Patron_Rig'))
bpy.context.collection.objects.link(arm)
bpy.context.view_layer.objects.active = arm
arm.select_set(True)
bpy.ops.object.mode_set(mode='EDIT')
for name,parent in relations:
    bone = arm.data.edit_bones.new(name)
    bone.head = P[name]
    children = [child for child, p in relations if p == name]
    end = children[0] if children else None
    if name == 'Spine2': end = 'Neck'
    if name.endswith('Hand'): end = name+'Middle1'
    bone.tail = P[end] if end else Vector(P[name])+Vector((0,0,.045))
    if parent: bone.parent = arm.data.edit_bones[parent]
bpy.ops.object.mode_set(mode='OBJECT')

verts, groups, faces, uvs = [], [], [], []


def add(p, weights):
    i = len(verts)
    verts.append(p)
    groups.append(weights)
    return i


def uv(tile, s, t):
    return ((tile%4+.023+.954*s)/4, 1-(tile//4+.023+.954*(1-t))/3)


def face(ids, tile, coords, reverse=False):
    if reverse: ids, coords = ids[::-1], coords[::-1]
    faces.append(ids)
    uvs.append([uv(tile,s,t) for s,t in coords])


def weight(a, b=None, t: float = 0):
    return {a:1-t, b:t} if b and 0<t<1 else {b if b and t>=1 else a:1}


def loft(rows, tile, *, n=32, axis='z', sign=1, folds: float = 0, panels=None, mask=False):
    """Cross sections: (station, x/y-or-z center, depth center, radii, weights)."""
    start = len(verts)
    for station, xc, yc, rx, ry, weights in rows:
        for j in range(n):
            theta = (j/n-.5)*TAU
            w = 1+folds*(.7*m.cos(8*theta)+.3*m.cos(13*theta+station*4))
            a = xc+rx*m.sin(theta)*w
            b = yc-ry*m.cos(theta)*w
            add((a,b,station) if axis=='z' else (sign*station,b,a),weights)
    reverse = axis=='x' and sign==1
    for k in range(len(rows)-1):
        for j in range(n):
            i = start+k*n+j
            nxt = start+k*n+(j+1)%n
            material = panels(k,j,n) if panels else tile
            t0,t1 = k/(len(rows)-1), (k+1)/(len(rows)-1)
            if mask:
                lo,hi = rows[0][0],rows[-1][0]
                t0,t1 = ((rows[u][0]-lo)/(hi-lo) for u in (k,k+1))
            face([i,nxt,nxt+n,i+n],material,[(j/n,t0),((j+1)/n,t0),((j+1)/n,t1),(j/n,t1)],reverse)
    for k in (0,len(rows)-1):
        ids = list(range(start+k*n,start+(k+1)*n))
        face(ids,tile,[(.5+.4*m.sin(TAU*j/n),.5+.4*m.cos(TAU*j/n)) for j in range(n)],reverse ^ (k==0))


# Fitted wrap torso and a short stepped mantle. Longer cloth has independent leg panels.
loft([(z,0,0,x,y,weight(a,b,t)) for z,x,y,a,b,t in [
    (.99,.245,.143,'Hips','Spine',0),(1.13,.251,.155,'Hips','Spine',.14),
    (1.24,.208,.143,'Hips','Spine',.86),(1.35,.209,.145,'Spine','Spine1',.82),
    (1.49,.25,.153,'Spine1','Spine2',.58),(1.59,.283,.151,'Spine1','Spine2',.86),
    (1.70,.297,.146,'Spine2',None,0),(1.78,.135,.108,'Spine2','Neck',.15),
    (1.848,.078,.077,'Neck',None,0)]],0,folds=.032,
    panels=lambda k,j,n: 1 if abs(j-16)<4 else 9 if j%8==0 else 0)
loft([(z,0,.003,x,y,weight('Spine2','Neck',b)) for z,x,y,b in [
    (1.583,.282,.166,0),(1.634,.317,.169,0),(1.650,.337,.165,0),
    (1.724,.287,.151,.06),(1.777,.165,.125,.15),(1.869,.106,.092,.42)]],1,
    panels=lambda k,j,n: 3 if k==1 else 2 if (j==12 or j==19) else 1)
loft([(z,0,0,x,y,weight('Hips','Spine',q)) for z,x,y,q in [
    (1.166,.238,.165,.31),(1.185,.235,.162,.43),(1.213,.225,.156,.57),
    (1.244,.218,.153,.80),(1.254,.217,.154,.88)]],11,panels=lambda k,j,n: 3 if k in (0,3) else 2)
# Front/back crossed lapels, plus tall stiff collar, mapped onto the same mesh.
for s in (-1,1):
    strips = [(1.245,-s*.059,-.160,.027,weight('Hips','Spine',.83)),
              (1.353,s*.034,-.153,.031,weight('Spine','Spine1',.83)),
              (1.488,s*.094,-.158,.032,weight('Spine1','Spine2',.56)),
              (1.590,s*.125,-.166,.042,weight('Spine1','Spine2',.86)),
              (1.726,s*.157,-.131,.053,weight('Spine2','Neck',.04)),
              (1.860,s*.095,-.090,.038,weight('Spine2','Neck',.43)),
              (1.914,s*.086,-.043,.024,weight('Neck','Head',.06))]
    for (z,x,y,w,a),(zz,xx,yy,ww,b) in zip(strips,strips[1:]):
        for h0,h1,tile in [(-1,-.72,3),(-.72,.72,2),(.72,1,3)]:
            ids=[add(p,q) for p,q in [((x+w*h0,y,z),a),((x+w*h1,y,z),a),
                  ((xx+ww*h1,yy,zz),b),((xx+ww*h0,yy,zz),b)]]
            face(ids,tile,[(0,0),(1,0),(1,1),(0,1)])

for s,side in [(1,'Left'),(-1,'Right')]:
    W = lambda a,b=None,t=0.0: weight(side+a,side+b if b else None,t)
    legrows = []
    for z,x,y,rx,ry,w in [(.155,.171,.011,.165,.166,W('Leg','Foot',.12)),
        (.185,.171,.008,.162,.164,W('Leg','Foot',.08)),(.233,.168,.004,.155,.150,W('Leg')),
        (.357,.161,-.014,.155,.147,W('Leg')),(.498,.151,-.019,.156,.155,W('Leg')),
        (.570,.148,-.022,.154,.150,W('UpLeg','Leg',.55)),(.655,.144,-.013,.151,.149,W('UpLeg','Leg',.12)),
        (.83,.141,0,.144,.150,W('UpLeg')),(1.02,.130,0,.139,.148,W('UpLeg')),
        (1.16,.116,-.001,.123,.151,weight(side+'UpLeg','Hips',.83)),
        (1.222,.105,0,.108,.142,weight('Hips','Spine',.58))]:
        legrows.append((z,s*x,y,rx,ry,w))
    loft(legrows,0,folds=.10,panels=lambda k,j,n: (3 if k==0 else 2 if k==1 else 1 if j in (10,11,20,21) else 0))
    # Split front over-robe: on either side of the opening it follows its own
    # thigh and knee, with the upper stations sewn into the sash.
    drape = [(1.217,.102,-.169,.205,weight('Hips','Spine',.58)),
             (1.094,.116,-.171,.208,weight(side+'UpLeg','Hips',.76)),
             (.879,.147,-.177,.199,W('UpLeg')),
             (.686,.155,-.184,.182,W('UpLeg','Leg',.07)),
             (.583,.162,-.194,.151,W('UpLeg','Leg',.44)),
             (.467,.166,-.184,.107,W('Leg')),
             (.427,.175,-.180,.067,W('Leg'))]
    columns = [-1,-.87,-.31,0,.31,.87,1]
    for k,(row,nxt) in enumerate(zip(drape,drape[1:])):
        for j,(left,right) in enumerate(zip(columns,columns[1:])):
            def at(sec,c):
                z,x,y,w,b = sec
                return (s*(x+w*.5*c), y+.019*c*c, z), b
            tile = 3 if j in (0,5) or k==5 else 2 if j in (2,3) else 1
            for back in (False,True):
                reverse = (s == 1) ^ back
                ids = [add((x,y+.002*back,z),b) for (x,y,z),b in
                       [at(row,left),at(row,right),at(nxt,right),at(nxt,left)]]
                face(ids,tile,[(0,1),(1,1),(1,0),(0,0)],reverse)
    loft([(z,s*.132,y,rx,ry,W('Foot')) for z,y,rx,ry in [(0,-.054,.068,.162),
          (.035,-.060,.074,.170),(.062,-.060,.070,.165),(.11,-.024,.062,.103),(.235,.008,.061,.068)]],
          4,panels=lambda k,j,n: 11 if k==0 else 4)
    loft([(x,z,y,rz,ry,w) for x,z,y,rz,ry,w in [(.239,1.701,0,.124,.102,W('Shoulder','Arm',.65)),
          (.326,1.706,0,.132,.116,W('Arm')),(.46,1.701,0,.13,.108,W('Arm')),
          (.535,1.699,0,.12,.102,W('Arm','ForeArm',.19)),(.584,1.696,0,.117,.098,W('Arm','ForeArm',.55)),
          (.639,1.688,.004,.112,.092,W('Arm','ForeArm',.93)),(.744,1.666,.004,.147,.104,W('ForeArm')),
          (.804,1.650,.006,.158,.113,W('ForeArm')),(.826,1.65,.006,.156,.111,W('ForeArm')),
          (.832,1.681,0,.059,.060,W('ForeArm','Hand',.12))]],0,axis='x',sign=s,folds=.065,
          panels=lambda k,j,n: 3 if k==7 else 2 if k in (6,8) else 1 if j in (9,10,20,21) else 0)
    loft([(x,1.684,0,rz,ry,W('ForeArm','Hand',q)) for x,rz,ry,q in [(.799,.037,.040,.03),
          (.868,.030,.052,.72),(.918,.035,.060,1),(.980,.023,.055,1)]],5,axis='x',sign=s,n=16)
    for finger in ('Thumb','Index','Middle','Ring','Pinky'):
        rr=[]
        for k in range(4):
            x,y,z=P[f'{side}Hand{finger}{k+1}']
            rad = (.017 if finger!='Pinky' else .013) * (1-.21*k)
            # Blend across the middle knuckles so deep donor curls don't tear
            # a whole loft band between rigidly weighted stations.
            if k in (1, 2):
                wgt = W(f'Hand{finger}{k}', f'Hand{finger}{k+1}', .5)
            else:
                wgt = W(f'Hand{finger}{min(k+1,3)}')
            rr.append((abs(x),z,y,rad,rad,wgt))
        loft(rr,6,axis='x',sign=s,n=10,panels=lambda k,j,n: 4 if k==2 else 5)

# Skull/hood behind a completely featureless lacquer shell. No donor facial geometry.
loft([(z,0,y,rx,ry,weight('Head')) for z,y,rx,ry in [(1.807,.031,.058,.062),
      (1.845,.030,.096,.087),(1.955,.038,.116,.114),(2.047,.041,.118,.116),
      (2.121,.028,.083,.084),(2.153,.022,.013,.027)]],4)
loft([(z,0,y,rx,ry,weight('Head')) for z,y,rx,ry in [(1.827,-.046,.032,.052),
      (1.845,-.055,.058,.072),(1.883,-.052,.082,.088),(1.933,-.049,.101,.106),
      (1.996,-.049,.109,.107),(2.054,-.039,.099,.112),(2.096,-.032,.069,.088),
      (2.116,-.035,.037,.053),(2.123,-.037,.009,.022)]],10,n=64,mask=True)
# Four low-poly cabochon rings: one ruby on the brow, and three subdued robe clasps.
def jewel(c,rx,rz,height,joint,tile):
    x,y,z=c
    # Pointed ellipse, sharp metal setting rim; most glitter is baked hue contrast.
    rim=[add((x+rx*m.sin(j*TAU/8),y,z+rz*m.cos(j*TAU/8)),joint) for j in range(8)]
    top=add((x,y-height,z),joint)
    for j in range(8):
        face([rim[j],top,rim[(j+1)%8]],tile if j%3 else min(tile+1,11),[(0,0),(.5,1),(1,0)])

jewel((-.014,-.139,2.061),.028,.032,.021,weight('Head'),3)
jewel((-.014,-.156,2.064),.016,.023,.022,weight('Head'),7)
for s in (-1,1):
    jewel((s*.148,-.175,1.627),.022,.028,.018,weight('Spine2'),3)
jewel((0,-.166,1.210),.055,.045,.023,weight('Hips','Spine',.52),3)

mesh=bpy.data.meshes.new('Body_Base')
mesh.from_pydata(verts,[],faces)
mesh.update()
body=bpy.data.objects.new('Body_Base',mesh)
bpy.context.collection.objects.link(body)
uv_layer=mesh.uv_layers.new(name='Patron_Atlas')
for p,coords in zip(mesh.polygons,uvs):
    p.use_smooth = len(p.vertices)==4
    for loop, coord in zip(p.loop_indices,coords):
        uv_layer.data[loop].uv=coord
for name in P:
    group=body.vertex_groups.new(name=name)
    for i,w in enumerate(groups):
        if name in w: group.add([i],w[name],'REPLACE')
body.parent=arm
mod=body.modifiers.new('Original patron skin','ARMATURE')
mod.object=arm

with tempfile.TemporaryDirectory(dir=os.environ.get('SHOWDOWN_ART_SCRATCH')) as tmp:
    image_path=Path(tmp)/'Iuchiban_BaseColor.png'
    atlas(image_path)
    im=bpy.data.images.load(str(image_path))
    im.pack()
    mat=bpy.data.materials.new('Patron | lacquer, brocade, and brass')
    mat.use_nodes=True
    bsdf=mat.node_tree.nodes.get('Principled BSDF')
    bsdf.inputs['Roughness'].default_value=.54
    tex=mat.node_tree.nodes.new('ShaderNodeTexImage')
    tex.image=im
    mat.node_tree.links.new(tex.outputs['Color'],bsdf.inputs['Base Color'])
    body.data.materials.append(mat)
    bpy.ops.export_scene.gltf(filepath=str(OUT),export_format='GLB',export_animations=False,
                              export_skins=True,export_influence_nb=4,export_yup=True)
