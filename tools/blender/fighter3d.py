"""Hunyuan3D fighter GLB -> rigged, cel-shaded sprite frames in the 2D cut-out framing (see tools/render3d.py).

Runs inside Blender 5.3 (background, bundled Python; numpy + mathutils only):
  blender -b --factory-startup --python tools/blender/fighter3d.py -- prep   <glb> <work>
  blender -b --factory-startup --python tools/blender/fighter3d.py -- rig    <work>
  blender -b --factory-startup --python tools/blender/fighter3d.py -- render <work> <job.json> <out_dir>
The stages hand over through <work>: norm.blend + views.json (prep), joints2d.json (ViTPose, written by
tools/render3d.py detect), rig.json (rig constants from the driver), rigged.blend (rig).

Conventions (Blender, Z up): the figure faces +X, its anatomical left is +Y, feet at Z = 0, the root (ground
between the ankles) at the origin, 1 unit = 1 m. Bones: hips spine chest neck head, shoulder/upper_arm/forearm/hand
.L/.R, thigh/shin/foot .L/.R. Frame data (job.json) comes in already converted to this space by the driver.
"""
import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector
from mathutils.bvhtree import BVHTree

PREP_RES, PREP_ORTHO, PREP_H = 1024, 1.9, 1.7      # detection views: 1024 px, 1.9 m tall frame, figure 1.7 m tall
VIEW_ANGLES = (0, 90, 180, 270)                       # camera azimuths around Z (deg); Hunyuan faces -Y = 270
SIDES = ("L", "R")
SIZE, PPM, FRAME_ROOT = 1024, 300.0, (430, 930)      # = tools/rig2d.py
OUTLINE_PX, OUTLINE_RGB = 2.4, (0.06, 0.045, 0.045)
SHOULDER_SHARE = 0.35                                # clavicle share of the arm swing
BANDS = ((0.0, 0.58), (0.3, 0.8), (0.62, 1.0))       # (lighting value from, multiplier): 3 cel tones


# ---------------------------------------------------------------------------------------------- small helpers
def log(*a):
    print("[fighter3d]", *a, flush=True)


def activate(obj, select=()):
    bpy.ops.object.select_all(action="DESELECT")
    for o in (obj, *select):
        o.select_set(True)
    bpy.context.view_layer.objects.active = obj


def apply_mod(obj, mod):
    activate(obj)
    bpy.ops.object.modifier_apply(modifier=mod.name)


def mesh_obj():
    return next(o for o in bpy.data.objects if o.type == "MESH" and o.get("fighter"))


def verts_world(obj):
    co = np.empty(len(obj.data.vertices) * 3)
    obj.data.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    M = np.array(obj.matrix_world)
    return co @ M[:3, :3].T + M[:3, 3]


def set_engine(scene, *names):
    for n in names:
        try:
            scene.render.engine = n
            return n
        except TypeError:
            continue
    raise RuntimeError("no render engine among %s" % (names,))


def ortho_camera(scene, name, right, up, center, scale, dist=20.0):
    """Orthographic camera whose image x axis is `right`, y axis `up`, centred on `center`."""
    r, u = Vector(right).normalized(), Vector(up).normalized()
    back = r.cross(u)
    cam = bpy.data.cameras.new(name)
    cam.type, cam.ortho_scale, cam.clip_start, cam.clip_end = "ORTHO", scale, 0.1, 2 * dist
    cam.sensor_fit = "HORIZONTAL"
    obj = bpy.data.objects.new(name, cam)
    scene.collection.objects.link(obj)
    R = Matrix((r, u, back)).transposed()
    obj.matrix_world = Matrix.Translation(Vector(center) + back * dist) @ R.to_4x4()
    scene.camera = obj
    return obj


# ---------------------------------------------------------------------------------------------- stage 1: prep
def prep(glb, work):
    work.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(glb))
    meshes = [o for o in bpy.data.objects if o.type == "MESH"]
    for o in [o for o in bpy.data.objects if o.type != "MESH"]:
        for c in o.children:
            c.matrix_parent_inverse = Matrix()
    for o in meshes:                                   # bake the GLB node transforms (glTF Y-up -> Blender Z-up)
        mw = o.matrix_world.copy()
        o.parent = None
        o.matrix_world = mw
    for o in [o for o in bpy.data.objects if o.type != "MESH"]:
        bpy.data.objects.remove(o)
    if len(meshes) > 1:
        activate(meshes[0], meshes[1:])
        bpy.ops.object.join()
    obj = [o for o in bpy.data.objects if o.type == "MESH"][0]
    activate(obj)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    obj.name, obj["fighter"] = "fighter", 1
    P = verts_world(obj)
    ext = P.max(0) - P.min(0)
    info = {"glb": str(glb), "tris": sum(len(p.vertices) - 2 for p in obj.data.polygons),
            "import_extent_xyz": [round(float(v), 4) for v in ext],
            "images": [[i.name, list(i.size)] for i in bpy.data.images]}
    up = int(np.argmax(ext))                           # a standing figure: the longest extent is its height
    if up != 2:                                        # (Hunyuan GLBs are glTF Y-up: Z after import, no turn)
        R = Matrix.Rotation(math.radians(90), 4, "X" if up == 1 else "Y")
        obj.data.transform(R)
        P = verts_world(obj)
    info["up_axis_after_import"] = "XYZ"[up]
    lo, hi = P.min(0), P.max(0)
    k = PREP_H / (hi[2] - lo[2])
    c = Vector(((lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, lo[2]))
    obj.data.transform(Matrix.Scale(k, 4) @ Matrix.Translation(-c))
    info["import_height"] = round(float(hi[2] - lo[2]), 4)
    info["prep_scale"] = k
    for p in obj.data.polygons:
        p.use_smooth = True
    for img in bpy.data.images:
        if img.source in ("FILE", "GENERATED") and not img.packed_file and img.has_data:
            img.pack()
    # four views around the figure for ViTPose (picks the front; Hunyuan faces -Y)
    scene = bpy.context.scene
    set_engine(scene, "BLENDER_WORKBENCH")
    scene.display.shading.light = "FLAT"
    scene.display.shading.color_type = "TEXTURE"
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = PREP_RES
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "Standard"
    views = []
    for a in VIEW_ANGLES:
        d = Vector((math.cos(math.radians(a)), math.sin(math.radians(a)), 0))
        right = Vector((0, 0, 1)).cross(d)
        cam = ortho_camera(scene, "view%d" % a, right, (0, 0, 1), (0, 0, PREP_ORTHO / 2 - 0.1), PREP_ORTHO)
        scene.render.filepath = str(work / ("view_%03d.png" % a))
        bpy.ops.render.render(write_still=True)
        bpy.data.objects.remove(cam)
        views.append({"angle": a, "png": "view_%03d.png" % a})
    info.update(views=views, res=PREP_RES, ortho=PREP_ORTHO, center_z=PREP_ORTHO / 2 - 0.1)
    (work / "views.json").write_text(json.dumps(info, indent=1))
    bpy.ops.wm.save_as_mainfile(filepath=str(work / "norm.blend"), compress=True)
    log("prep", glb.name, info["tris"], "tris; extent", info["import_extent_xyz"], "-> up", info["up_axis_after_import"])


# ---------------------------------------------------------------------------------------------- stage 2: rig
def lift(bvh, y, z, lo_x=-3.0, hi_x=3.0):
    """3-D joint behind the front-view pixel (y, z): the middle of the first solid run along the view ray."""
    for r in (0.0, 0.006, 0.012, 0.02, 0.03, 0.045):  # a joint that falls just outside the silhouette: look around
        rings = [(0, 0)] if r == 0 else [(r * math.cos(t), r * math.sin(t)) for t in np.linspace(0, 2 * math.pi, 12, endpoint=False)]
        best = None
        for dy, dz in rings:
            o = Vector((hi_x, y + dy, z + dz))
            hit = bvh.ray_cast(o, Vector((-1, 0, 0)))
            if hit[0] is None:
                continue
            front = hit[0].x
            ex = bvh.ray_cast(hit[0] + Vector((-1e-4, 0, 0)), Vector((-1, 0, 0)))
            back_hit = bvh.ray_cast(Vector((lo_x, y + dy, z + dz)), Vector((1, 0, 0)))
            back = ex[0].x if ex[0] is not None else (back_hit[0].x if back_hit[0] is not None else front)
            if ex[0] is not None and front - back < 0.004 and back_hit[0] is not None:   # a thin shell: use the far side
                back = back_hit[0].x
            cand = (abs(dy) + abs(dz), (front + back) / 2)
            best = cand if best is None or cand[0] < best[0] else best
        if best is not None:
            return best[1]
    return None


def rig(work):
    bpy.ops.wm.open_mainfile(filepath=str(work / "norm.blend"))
    info = json.loads((work / "views.json").read_text())
    det = json.loads((work / "joints2d.json").read_text())
    rc = json.loads((work / "rig.json").read_text())
    obj = mesh_obj()
    a = det["front_angle"]
    obj.data.transform(Matrix.Rotation(math.radians(-a), 4, "Z"))      # the chosen front view now looks from +X
    res, s, cz = info["res"], info["ortho"] / info["res"], info["center_z"]
    J2 = det["views"][str(a)]
    bm = bmesh.new(); bm.from_mesh(obj.data)
    nv = len(bm.verts)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)    # weld the UV-seam splits of the GLB (UVs stay per loop)
    log("welded", nv - len(bm.verts), "seam verts")
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(obj.data); bm.free()
    bvh = BVHTree.FromObject(obj, bpy.context.evaluated_depsgraph_get())
    P = verts_world(obj)

    # -- 2-D joints -> 3-D (front/back surfaces through the mesh)
    J, conf = {}, {}
    for n, (u, v, c) in J2.items():
        y, z = (u - res / 2) * s, cz + (res / 2 - v) * s
        x = lift(bvh, y, z)
        conf[n] = c
        J[n] = np.array([x if x is not None else 0.0, y, z])
    # COCO names -> anatomical sides (l = +Y); symmetrise the rest pose about the body's midline
    mid_y = np.mean([J[k][1] for k in ("lsho", "rsho", "lhip", "rhip")])
    for b in ("sho", "elb", "wri", "hip", "kne", "ank"):
        l, r = J["l" + b], J["r" + b]
        w = abs(((l[1] - mid_y) - (r[1] - mid_y)) / 2)
        x, z = (l[0] + r[0]) / 2, (l[2] + r[2]) / 2
        J["l" + b], J["r" + b] = np.array([x, mid_y + w, z]), np.array([x, mid_y - w, z])
    # root: the ground between the ankles -> origin
    shift = np.array([(J["lank"][0] + J["rank"][0]) / 2, mid_y, 0.0])
    obj.data.transform(Matrix.Translation(-Vector(shift)))
    P = P - shift
    J = {k: v - shift for k, v in J.items()}
    # body landmarks
    pel = (J["lhip"] + J["rhip"]) / 2
    sho = (J["lsho"] + J["rsho"]) / 2
    leg = np.mean([np.linalg.norm(J[s + "hip"] - J[s + "kne"]) + np.linalg.norm(J[s + "kne"] - J[s + "ank"]) for s in "lr"])
    blen = float(np.linalg.norm(sho - pel) + leg)
    k = rc["blen"] / blen                                 # = cutout.Figure: the rig's torso + leg length
    obj.data.transform(Matrix.Scale(k, 4))
    P, J, pel, sho = P * k, {n: v * k for n, v in J.items()}, pel * k, sho * k
    col = P[(np.abs(P[:, 1]) < 0.09) & (np.abs(P[:, 0] - sho[0]) < 0.25) & (P[:, 2] > sho[2])]
    top = np.array([sho[0], 0.0, float(col[:, 2].max()) if len(col) else sho[2] + 0.25])
    face = [n for n in ("nose", "leye", "reye") if conf.get(n, 0) > 0.4]
    if face:
        nose = np.mean([J[n] for n in face], 0)
        chin_z = nose[2] - 0.55 * (top[2] - nose[2])
    else:                                                  # no face found (headless test body): from the head top
        chin_z = sho[2] + 0.4 * (top[2] - sho[2])
    chin_z = float(np.clip(chin_z, sho[2] + 0.03, top[2] - 0.08))
    headp = np.array([sho[0] + 0.25 * (top[0] - sho[0]), 0.0, chin_z])
    top[0] = headp[0]
    L = {
        "pel": pel, "wst": pel + 0.35 * (sho - pel), "chs": pel + 0.68 * (sho - pel), "sho": sho, "hdp": headp,
        "top": top,
    }
    for side, c in (("L", "l"), ("R", "r")):
        for b in ("sho", "elb", "wri", "hip", "kne", "ank"):
            L[b + "." + side] = J[c + b]
        L["cla." + side] = sho + 0.3 * (J[c + "sho"] - sho)
        fore = J[c + "wri"] - J[c + "elb"]
        L["hnd." + side] = J[c + "wri"] + fore * 0.42
        foot = P[(np.abs(P[:, 1] - J[c + "ank"][1]) < 0.07) & (P[:, 2] < J[c + "ank"][2])]
        toe_x = float(foot[:, 0].max()) if len(foot) else J[c + "ank"][0] + 0.12
        L["toe." + side] = np.array([max(toe_x - 0.02, J[c + "ank"][0] + 0.06), J[c + "ank"][1], 0.03])

    # -- armature
    arm_data = bpy.data.armatures.new("rig")
    arm = bpy.data.objects.new("rig", arm_data)
    bpy.context.scene.collection.objects.link(arm)
    activate(arm)
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm_data.edit_bones
    spec = [("hips", "pel", "wst", None), ("spine", "wst", "chs", "hips"), ("chest", "chs", "sho", "spine"),
            ("neck", "sho", "hdp", "chest"), ("head", "hdp", "top", "neck")]
    for s in SIDES:
        spec += [("shoulder." + s, "cla." + s, "sho." + s, "chest"), ("upper_arm." + s, "sho." + s, "elb." + s, "shoulder." + s),
                 ("forearm." + s, "elb." + s, "wri." + s, "upper_arm." + s), ("hand." + s, "wri." + s, "hnd." + s, "forearm." + s),
                 ("thigh." + s, "hip." + s, "kne." + s, "hips"), ("shin." + s, "kne." + s, "ank." + s, "thigh." + s),
                 ("foot." + s, "ank." + s, "toe." + s, "shin." + s)]
    for name, h, t, parent in spec:
        b = eb.new(name)
        b.head, b.tail = Vector(L[h]), Vector(L[t])
        b.roll = 0
        b.use_connect = False
        if parent:
            b.parent = eb[parent]
    bpy.ops.object.mode_set(mode="OBJECT")

    # -- weights: bone heat on a watertight voxel proxy, transferred to the real mesh
    proxy = heat_proxy(obj, arm, rc.get("voxel", 0.009))
    fill_unweighted(proxy, arm)
    for g in list(obj.vertex_groups):
        obj.vertex_groups.remove(g)
    for b in arm_data.bones:
        obj.vertex_groups.new(name=b.name)
    dt = obj.modifiers.new("weights", "DATA_TRANSFER")
    dt.object, dt.use_vert_data = proxy, True
    dt.data_types_verts = {"VGROUP_WEIGHTS"}
    dt.vert_mapping = "POLYINTERP_NEAREST"
    dt.layers_vgroup_select_src, dt.layers_vgroup_select_dst = "ALL", "NAME"
    apply_mod(obj, dt)
    activate(obj)
    bpy.ops.object.vertex_group_limit_total(group_select_mode="ALL", limit=4)
    bpy.ops.object.vertex_group_normalize_all(group_select_mode="ALL", lock_active=False)
    if rc.get("skirt", True):
        skirt_weights(obj, L)
    fill_unweighted(obj, arm)
    bpy.data.objects.remove(proxy)
    obj.parent = arm
    am = obj.modifiers.new("armature", "ARMATURE")
    am.object = arm
    arm["rest"] = json.dumps({n: [float(x) for x in v] for n, v in L.items()})
    arm["scale"] = k * info["prep_scale"]
    meta = {"front_angle": a, "rig_scale": k, "glb_to_m": k * info["prep_scale"], "height_m": float(P[:, 2].max()),
            "blen_fighter_prep": blen, "joint_conf": conf, "rest": {n: [round(float(x), 4) for x in v] for n, v in L.items()}}
    (work / "rig_info.json").write_text(json.dumps(meta, indent=1))
    bpy.ops.wm.save_as_mainfile(filepath=str(work / "rigged.blend"), compress=True)
    log("rigged: front", a, "deg, scale", round(k, 4), "height", round(meta["height_m"], 3), "m")


def drop_islands(me, frac=0.02):
    """Delete the voxel proxy's loose bits (hair ends, specks): bone heat fails for every bone when they're there."""
    bm = bmesh.new(); bm.from_mesh(me); bm.verts.ensure_lookup_table()
    seen, comps = set(), []
    for v in bm.verts:
        if v.index in seen:
            continue
        st, c = [v], []
        seen.add(v.index)
        while st:
            x = st.pop(); c.append(x)
            for e in x.link_edges:
                y = e.other_vert(x)
                if y.index not in seen:
                    seen.add(y.index); st.append(y)
        comps.append(c)
    big = max(len(c) for c in comps)
    bmesh.ops.delete(bm, geom=[v for c in comps if len(c) < frac * big for v in c], context="VERTS")
    bm.to_mesh(me); bm.free()
    return len(comps)


def heat_proxy(obj, arm, voxel):
    """Voxel-remeshed copy of the mesh with bone-heat weights (retries coarser if the solver gives up)."""
    best = None
    for vs in (voxel, voxel * 1.45, voxel * 2.1):
        proxy = obj.copy(); proxy.data = obj.data.copy(); proxy.name = "proxy"
        bpy.context.scene.collection.objects.link(proxy)
        proxy.modifiers.clear()
        for g in list(proxy.vertex_groups):
            proxy.vertex_groups.remove(g)
        rm = proxy.modifiers.new("remesh", "REMESH")
        rm.mode, rm.voxel_size = "VOXEL", vs
        apply_mod(proxy, rm)
        n_isl = drop_islands(proxy.data)
        activate(arm, [proxy])
        bpy.ops.object.parent_set(type="ARMATURE_AUTO")
        n = len(proxy.data.vertices)
        ok = sum(1 for v in proxy.data.vertices if sum(g.weight for g in v.groups) > 1e-3) / max(1, n)
        log("proxy voxel %.4f: %d verts, %d islands, %.1f%% weighted by bone heat" % (vs, n, n_isl, 100 * ok))
        if best is None or ok > best[0]:
            if best:
                bpy.data.objects.remove(best[1])
            best = (ok, proxy)
        else:
            bpy.data.objects.remove(proxy)
        if ok > 0.98:
            break
    proxy = best[1]
    mw = proxy.matrix_world.copy()
    proxy.parent = None
    proxy.matrix_world = mw
    proxy.modifiers.clear()
    return proxy


def seg_dist(P, a, b):
    ab = b - a
    t = np.clip(((P - a) @ ab) / max(1e-9, ab @ ab), 0, 1)
    return np.linalg.norm(P - (a + t[:, None] * ab), axis=1)


def bone_segments(arm):
    return {b.name: (np.array(b.head_local), np.array(b.tail_local)) for b in arm.data.bones}


def fill_unweighted(obj, arm):
    """Vertices bone heat left without weights (it fails on some islands): nearest bones, smooth falloff."""
    P = verts_world(obj)
    total = np.zeros(len(P))
    for v in obj.data.vertices:
        total[v.index] = sum(g.weight for g in v.groups)
    miss = np.nonzero(total < 1e-3)[0]
    if not len(miss):
        return
    segs = bone_segments(arm)
    names = list(segs)
    D = np.stack([seg_dist(P[miss], *segs[n]) for n in names], 1)
    W = np.exp(-((D - D.min(1, keepdims=True)) / 0.03) ** 2)
    W[W < 0.05] = 0
    W /= W.sum(1, keepdims=True)
    groups = {g.name: g for g in obj.vertex_groups}
    for j, n in enumerate(names):
        g = groups.get(n) or obj.vertex_groups.new(name=n)
        for i in np.nonzero(W[:, j])[0]:
            g.add([int(miss[i])], float(W[i, j]), "REPLACE")
    log("filled", len(miss), "unweighted verts on", obj.name)


def skirt_weights(obj, L):
    """Robes and hakama: cloth far from either leg follows the hips and both legs half-and-half instead of
    splitting along the seam heat weighting draws between the legs."""
    P = verts_world(obj)
    knee_z = (L["kne.L"][2] + L["kne.R"][2]) / 2
    pel_z = L["pel"][2]
    gap = abs(L["kne.L"][1] - L["kne.R"][1]) * 0.18      # cloth across the midline between the knees = a skirt
    bridge = (np.abs(P[:, 1]) < gap) & (np.abs(P[:, 2] - knee_z) < 0.06)
    if bridge.sum() < 20:
        log("no skirt (legs separate):", int(bridge.sum()), "midline verts at the knees")
        return
    d = {s: np.minimum(seg_dist(P, L["hip." + s], L["kne." + s]), seg_dist(P, L["kne." + s], L["ank." + s])) for s in SIDES}
    leg_r = 0.075 * (pel_z / 0.9)
    near = np.minimum(d["L"], d["R"])
    f = np.clip((near - leg_r) / leg_r, 0, 1) * np.clip((pel_z - 0.04 - P[:, 2]) / 0.12, 0, 1)
    f *= (P[:, 2] > 0.015)
    idx = np.nonzero(f > 0.02)[0]
    if not len(idx):
        return
    gi = {g.index: g.name for g in obj.vertex_groups}
    groups = {g.name: g for g in obj.vertex_groups}
    hi = max(0.0, knee_z)
    for i in idx:
        v = obj.data.vertices[int(i)]
        w = {gi[g.group]: g.weight for g in v.groups}
        fi = float(f[i])
        legs = {"L": sum(w.get(n + ".L", 0) for n in ("thigh", "shin", "foot")),
                "R": sum(w.get(n + ".R", 0) for n in ("thigh", "shin", "foot"))}
        low = float(np.clip((hi - P[i, 2]) / max(1e-3, hi), 0, 1))       # below the knee the hem swings with the shins
        new = {n: x * (1 - fi) for n, x in w.items()}
        share = {"hips": 0.5 - 0.25 * low}
        for s in SIDES:
            share["thigh." + s] = (0.25 - 0.1 * low)
            share["shin." + s] = 0.125 * low * 2 * 0.5 + 0.0 * legs[s]
        tot = sum(share.values())
        for n, x in share.items():
            new[n] = new.get(n, 0) + fi * x / tot
        for n, x in new.items():
            groups[n].add([int(i)], float(x), "REPLACE")
    log("skirt blend on", len(idx), "verts")


# ---------------------------------------------------------------------------------------------- stage 3: render
def cel_material(src, name):
    """Texture x 3 cel bands of the lighting (Shader to RGB -> constant ramp), emitted unlit."""
    tex = None
    if src and src.use_nodes:
        tex = next((n.image for n in src.node_tree.nodes if n.type == "TEX_IMAGE" and n.image), None)
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    diff = nt.nodes.new("ShaderNodeBsdfDiffuse")
    diff.inputs["Color"].default_value = (1, 1, 1, 1)
    s2r = nt.nodes.new("ShaderNodeShaderToRGB")
    bw = nt.nodes.new("ShaderNodeRGBToBW")
    ramp = nt.nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.interpolation = "CONSTANT"
    els = ramp.color_ramp.elements
    while len(els) < len(BANDS):
        els.new(0.5)
    for e, (pos, val) in zip(els, BANDS):
        e.position, e.color = pos, (val, val, val, 1)
    mul = nt.nodes.new("ShaderNodeMix")
    mul.data_type, mul.blend_type = "RGBA", "MULTIPLY"
    mul.inputs["Factor"].default_value = 1.0
    emit = nt.nodes.new("ShaderNodeEmission")
    nt.links.new(diff.outputs[0], s2r.inputs[0])
    nt.links.new(s2r.outputs["Color"], bw.inputs[0])
    nt.links.new(bw.outputs[0], ramp.inputs[0])
    nt.links.new(ramp.outputs["Color"], mul.inputs["B"])
    if tex:
        t = nt.nodes.new("ShaderNodeTexImage")
        t.image = tex
        nt.links.new(t.outputs["Color"], mul.inputs["A"])
    else:
        col = src.diffuse_color if src else (0.8, 0.8, 0.8, 1)
        mul.inputs["A"].default_value = col
    nt.links.new(mul.outputs["Result"], emit.inputs["Color"])
    nt.links.new(emit.outputs[0], out.inputs["Surface"])
    return m


def setup_look(scene, obj):
    mats = [s.material for s in obj.material_slots] or [None]
    obj.data.materials.clear()
    for i, src in enumerate(mats):
        obj.data.materials.append(cel_material(src, "cel%d" % i))
    ol = bpy.data.materials.new("outline")
    ol.use_nodes = True
    nt = ol.node_tree; nt.nodes.clear()
    e = nt.nodes.new("ShaderNodeEmission"); e.inputs["Color"].default_value = (*OUTLINE_RGB, 1)
    o = nt.nodes.new("ShaderNodeOutputMaterial"); nt.links.new(e.outputs[0], o.inputs["Surface"])
    ol.use_backface_culling = True
    for m in obj.data.materials:
        m.use_backface_culling = False
    n_mat = len(obj.data.materials)
    obj.data.materials.append(ol)
    sol = obj.modifiers.new("outline", "SOLIDIFY")               # inverted hull, after the armature
    sol.thickness, sol.offset = OUTLINE_PX / PPM, 1.0
    sol.use_flip_normals, sol.use_rim = True, False
    sol.material_offset = n_mat
    sol.use_even_offset = False
    # light: a key sun from the camera side, above; nothing else (the bands carry the shading)
    sun = bpy.data.lights.new("key", "SUN")
    sun.energy, sun.angle = math.pi, math.radians(3)
    so = bpy.data.objects.new("key", sun)
    scene.collection.objects.link(so)
    so.rotation_euler = (math.radians(50), 0, math.radians(30))   # from front-right-above in the camera's view
    w = scene.world or bpy.data.worlds.new("w")
    scene.world = w
    w.use_nodes = True
    bg = w.node_tree.nodes.get("Background")
    if bg:
        bg.inputs["Color"].default_value = (0, 0, 0, 1)
        bg.inputs["Strength"].default_value = 0.0
    set_engine(scene, "BLENDER_EEVEE", "BLENDER_EEVEE_NEXT")
    ee = scene.eevee
    for attr, val in (("taa_render_samples", 32), ("use_shadows", True), ("shadow_ray_count", 2), ("shadow_step_count", 8)):
        if hasattr(ee, attr):
            setattr(ee, attr, val)
    scene.render.film_transparent = True
    scene.render.filter_size = 1.2
    scene.render.resolution_x = scene.render.resolution_y = SIZE
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.color_depth = "8"
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.look = "None"
    scene.view_settings.exposure, scene.view_settings.gamma = 0, 1


def fight_camera(scene, yaw):
    """Rig2d.project: screen x = x cos(yaw) + z sin(yaw) (rig x fwd, z left) -> Blender (x, -z, y)."""
    right = Vector((math.cos(yaw), -math.sin(yaw), 0))
    up = Vector((0, 0, 1))
    c = right * ((SIZE / 2 - FRAME_ROOT[0]) / PPM) + up * ((FRAME_ROOT[1] - SIZE / 2) / PPM)
    return ortho_camera(scene, "fight", right, up, c, SIZE / PPM)


def V(a):
    return Vector([float(x) for x in a])


def ik2(root, target, l1, l2, pole):
    d = target - root
    dist = min(max(d.length, abs(l1 - l2) + 1e-3), (l1 + l2) * 0.9995)
    d = d.normalized()
    n = d.cross(pole - root)
    if n.length < 1e-6:
        n = d.orthogonal()
    n.normalize()
    a = math.acos(max(-1.0, min(1.0, (l1 * l1 + dist * dist - l2 * l2) / (2 * l1 * dist))))
    u = Quaternion(n, a) @ d
    return root + u * l1, root + d * dist


def hinge_frames(u, f, bend0):
    """(upper, lower) rotation frames of a hinge chain: shared hinge axis h = u x b."""
    b = f - u * f.dot(u)
    if b.length < 0.05:
        b = bend0 - u * bend0.dot(u)
    b.normalize()
    h = u.cross(b).normalized()
    up = Matrix((h, u, h.cross(u))).transposed()
    lo = Matrix((h, f, h.cross(f))).transposed()
    return up, lo


class Poser:
    def __init__(self, arm):
        self.arm = arm
        self.R = {n: V(v) for n, v in json.loads(arm["rest"]).items()}
        R = self.R
        self.len = {}
        for s in SIDES:
            self.len["arm." + s] = ((R["elb." + s] - R["sho." + s]).length, (R["wri." + s] - R["elb." + s]).length)
            self.len["leg." + s] = ((R["kne." + s] - R["hip." + s]).length, (R["ank." + s] - R["kne." + s]).length)
        fwd = Vector((1, 0, 0))
        self.rest_frames = {}
        for s in SIDES:
            for limb, a, b, c, bend in (("arm", "sho", "elb", "wri", fwd), ("leg", "hip", "kne", "ank", -fwd)):
                u0 = (R[b + "." + s] - R[a + "." + s]).normalized()
                f0 = (R[c + "." + s] - R[b + "." + s]).normalized()
                self.rest_frames[limb + "." + s] = hinge_frames(u0, f0, bend)

    def pose(self, fr):
        """fr: Blender-space rig data for one frame (see tools/render3d.py frame_data)."""
        R, G = self.R, {}
        q = {k: Matrix(fr[k]) for k in ("Rh", "Rc", "Rhd", "Rfall")}
        slerp = lambda a, b, t: a.to_quaternion().slerp(b.to_quaternion(), t).to_matrix()
        Q = {"hips": q["Rh"], "spine": slerp(q["Rh"], q["Rc"], 0.5), "chest": q["Rc"],
             "neck": slerp(q["Rc"], q["Rhd"], 0.5), "head": q["Rhd"]}
        rig = {k: V(v) for k, v in fr["pts"].items()}
        kz = R["pel"].z / fr["rest_pel_z"]
        pel_t = rig["pel"] * kz

        def xf(rot, pivot_rest, pivot_new):
            return Matrix.Translation(pivot_new) @ rot.to_4x4() @ Matrix.Translation(-pivot_rest)
        G["hips"] = xf(Q["hips"], R["pel"], pel_t)
        G["spine"] = xf(Q["spine"], R["wst"], G["hips"] @ R["wst"])
        G["chest"] = xf(Q["chest"], R["chs"], G["spine"] @ R["chs"])
        G["neck"] = xf(Q["neck"], R["sho"], G["chest"] @ R["sho"])
        G["head"] = xf(Q["head"], R["hdp"], G["neck"] @ R["hdp"])
        for s in SIDES:
            G["shoulder." + s] = G["chest"]
            for limb, a, b, c, par, bones, k_rig in (
                    ("arm", "sho", "elb", "wri", G["chest"], ("upper_arm", "forearm", "hand"), fr["rig_arm"]),
                    ("leg", "hip", "kne", "ank", G["hips"], ("thigh", "shin", "foot"), fr["rig_leg"])):
                l1, l2 = self.len[limb + "." + s]
                root = par @ R[a + "." + s]
                k = (l1 + l2) / k_rig
                tgt = root + (rig[c + "." + s] - rig[a + "." + s]) * k
                if limb == "arm":                        # the clavicle takes a share of a raised / swung arm
                    u_rest = Q["chest"] @ (R["wri." + s] - R["sho." + s]).normalized()
                    swing = u_rest.rotation_difference((tgt - root).normalized())
                    sh = Quaternion().slerp(swing, SHOULDER_SHARE).to_matrix() @ Q["chest"]
                    cla = G["chest"] @ R["cla." + s]
                    G["shoulder." + s] = xf(sh, R["cla." + s], cla)
                    root = G["shoulder." + s] @ R[a + "." + s]
                    tgt = root + (rig[c + "." + s] - rig[a + "." + s]) * k
                pole = root + (rig[b + "." + s] - rig[a + "." + s]) * k
                mid, end = ik2(root, tgt, l1, l2, pole)
                up0, lo0 = self.rest_frames[limb + "." + s]
                bend0 = (Q["chest"] if limb == "arm" else Q["hips"]) @ Vector((1 if limb == "arm" else -1, 0, 0))
                up1, lo1 = hinge_frames((mid - root).normalized(), (end - mid).normalized(), bend0)
                G[bones[0] + "." + s] = xf(up1 @ up0.transposed(), R[a + "." + s], root)
                G[bones[1] + "." + s] = xf(lo1 @ lo0.transposed(), R[b + "." + s], mid)
                end_rot = lo1 @ lo0.transposed()
                if limb == "leg":                        # the foot follows the shin, then levels out (grounded)
                    toe0 = R["toe." + s] - R["ank." + s]
                    toe1 = end_rot @ toe0
                    flat = q["Rfall"] @ toe0
                    lam = 1.0 if fr["grounded"] else 0.5
                    fix = toe1.rotation_difference(toe1.lerp(flat, lam)).to_matrix()
                    end_rot = fix @ end_rot
                G[bones[2] + "." + s] = xf(end_rot, R[c + "." + s], end)
        if fr["grounded"]:                                # feet on the floor (cutout.Figure.joints_for)
            low = min((G["shin." + s] @ R["ank." + s]).z for s in SIDES)
            dz = R["ank.L"].z - low
            T = Matrix.Translation((0, 0, dz))
            G = {n: T @ m for n, m in G.items()}
        pb = self.arm.pose.bones
        for b in self.arm.data.bones:                    # parents first (data.bones is in hierarchy order)
            pose_arm = G[b.name] @ b.matrix_local
            if b.parent:
                par_pose = G[b.parent.name] @ b.parent.matrix_local
                basis = (b.parent.matrix_local.inverted() @ b.matrix_local).inverted() @ par_pose.inverted() @ pose_arm
            else:
                basis = b.matrix_local.inverted() @ pose_arm
            pb[b.name].matrix_basis = basis


def render(work, job_path, out):
    bpy.ops.wm.open_mainfile(filepath=str(work / "rigged.blend"))
    job = json.loads(Path(job_path).read_text())
    scene = bpy.context.scene
    obj = mesh_obj()
    arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    setup_look(scene, obj)
    fight_camera(scene, job["yaw"])
    for o in bpy.data.objects:
        if o.type == "CAMERA" and o.name != "fight":
            bpy.data.objects.remove(o)
    poser = Poser(arm)
    out.mkdir(parents=True, exist_ok=True)
    import time
    t0 = time.time()
    for i, fr in enumerate(job["frames"]):
        poser.pose(fr)
        scene.render.filepath = str(out / fr["file"])
        bpy.ops.render.render(write_still=True)
        if i % 25 == 0:
            log("frame", i + 1, "/", len(job["frames"]), fr["name"], "%.0fs" % (time.time() - t0))
    log("rendered", len(job["frames"]), "frames in %.0fs" % (time.time() - t0))


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1:]
    mode = argv[0]
    if mode == "prep":
        prep(Path(argv[1]), Path(argv[2]))
    elif mode == "rig":
        rig(Path(argv[1]))
    elif mode == "render":
        render(Path(argv[1]), argv[2], Path(argv[3]))
    else:
        raise SystemExit("mode: prep | rig | render")
