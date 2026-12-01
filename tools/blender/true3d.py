"""The user's own 3D fighters (art/True3d/<id>/) -> one rig, clothes bound to it, the weapons in the hands ->
cel-shaded frames in the cut-out framing, two layers per frame (see tools/true3d.py, the driver).

Runs inside Blender 5.3 (background):
  blender -b --factory-startup --python tools/blender/true3d.py -- prep   <id_dir> <work> <scale>
  blender -b --factory-startup --python tools/blender/true3d.py -- rig    <work>
  blender -b --factory-startup --python tools/blender/true3d.py -- render <work> <job.json> <out_dir>

Source conventions (art/True3d/Clothing.md, Weapons.md): glTF meters, +Y up, +Z front, ground at Y = 0. Clothing
"left" is the viewer's left in the front view (-X = the anatomical right); weapon hands / hips are anatomical.
Working space (= tools/blender/fighter3d.py): Blender Z up, the figure faces +X, its anatomical left is +Y, feet on
Z = 0, the root (ground between the ankles) at the origin. glTF (gx, gy, gz) -> (gz, gx, gy) * scale - shift.
<scale> = 1 / the roster's sprite scale, so the engine's own scale brings every fighter back to their true height.

prep    imports the base body, the clothing (one mesh, a 'part' attribute per vertex) and the weapons (mesh data
        kept in the weapon's local frame: +Y to the tip, grip at the origin); renders the body front-on for ViTPose.
rig     joints from ViTPose lifted through the body; armature; bone heat on the body (voxel proxy -> transfer);
        clothes bound to the same armature by rule per section (fit.json): weights transferred from the body and
        limited to the bones that section may follow, sleeves / wraps along their arm, robes and hakama blended
        between the hips and both thighs (kicks do not tear them), rigid plates / hats / pouches one uniform
        weight set (they move whole); body skin under the clothes masked for the outfit pass (no poke-through).
render  per frame the rig2d pose drives the rig (2-bone IK with the body's own limb lengths), the weapon is set
        in the palm along the pose's weapon line (support hand on the support grip), sheathed swords sit at the
        stow point and are drawn smoothly; renders 'outfit' (body + clothes + weapons) and 'base' (body + weapons).
"""
import json
import math
import re
import sys
import time
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector
from mathutils.bvhtree import BVHTree
from bpy_extras.object_utils import world_to_camera_view

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.append(str(Path(__file__).resolve().parents[1]))
import fighter3d as f3                                    # noqa: E402  (shared helpers: lift, heat proxy, camera, cel)

SIDES = ("L", "R")
FACE_OFF = 15                                              # deg the face turns from the camera toward the opponent
FACE_PITCH = 20                                            # deg the face may look up or down
G2B = Matrix(((0, 0, 1), (1, 0, 0), (0, 1, 0)))           # glTF axes -> working axes (rotation part)
IMP = Matrix(((1, 0, 0), (0, 0, -1), (0, 1, 0)))          # what Blender's glTF importer applies (Y up -> Z up)
PREP_RES, PREP_ORTHO, PREP_CZ = 1024, 2.3, 1.05
log = f3.log
BONES = ["hips", "spine", "chest", "neck", "head"] + [b + "." + s for s in SIDES for b in
                                                      ("shoulder", "upper_arm", "forearm", "hand", "thigh", "shin", "foot")]


def import_meshes(path):
    """Import a GLB into the empty scene; returns its mesh objects with the node transforms baked into the data."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    new = [o for o in bpy.data.objects if o not in before]
    meshes = [o for o in new if o.type == "MESH"]
    for o in meshes:
        if o.data.users > 1:
            o.data = o.data.copy()
        mw = o.matrix_world.copy()
        o.parent = None
        o.data.transform(mw)
        o.matrix_world = Matrix()
    for o in new:
        if o.type != "MESH":
            bpy.data.objects.remove(o)
    return meshes


def join(objs, name):
    f3.activate(objs[0], objs[1:])
    if len(objs) > 1:
        bpy.ops.object.join()
    o = bpy.context.view_layer.objects.active
    o.name = name
    return o


def pack_images():
    for img in bpy.data.images:
        if img.source in ("FILE", "GENERATED") and not img.packed_file and img.has_data:
            img.pack()


def correct_hiruma_face(body, scale, reference):
    import hiruma_face
    mesh = body.data
    co = np.empty(len(mesh.vertices) * 3, np.float32)
    mesh.vertices.foreach_get("co", co)
    fixed = hiruma_face.correct_surface(co.reshape(-1, 3)[:, [1, 2, 0]] / scale)
    mesh.vertices.foreach_set("co", np.ascontiguousarray(fixed[:, [2, 0, 1]] * scale).ravel())
    pixels, weight = hiruma_face.reference_projection(fixed)
    image = bpy.data.images.load(str(reference), check_existing=True)
    uv = (pixels + .5) / list(image.size)
    uv[:, 1] = 1 - uv[:, 1]
    vert = np.empty(len(mesh.loops), np.int32)
    mesh.loops.foreach_get("vertex_index", vert)
    original_uv = mesh.uv_layers.active.name
    ref_uv = mesh.uv_layers.new(name="Hiruma face reference")
    ref_uv.data.foreach_set("uv", uv[vert].astype(np.float32).ravel())
    mesh.uv_layers.active = mesh.uv_layers[original_uv]
    mesh.uv_layers.active.active_render = True
    attr = mesh.attributes.new("hiruma_face_weight", "FLOAT", "POINT")
    attr.data.foreach_set("value", weight.astype(np.float32))
    for mat in mesh.materials:
        nodes, links = mat.node_tree.nodes, mat.node_tree.links
        out = next(n for n in nodes if n.type == "OUTPUT_MATERIAL" and n.is_active_output)
        original = out.inputs["Surface"].links[0].from_socket
        coord = nodes.new("ShaderNodeUVMap"); coord.uv_map = ref_uv.name
        tex = nodes.new("ShaderNodeTexImage"); tex.image = image
        links.new(coord.outputs["UV"], tex.inputs["Vector"])
        strength = nodes.new("ShaderNodeAttribute"); strength.attribute_name = attr.name
        mask = nodes.new("ShaderNodeMath"); mask.operation = "MULTIPLY"
        links.new(strength.outputs["Fac"], mask.inputs[0]); links.new(tex.outputs["Alpha"], mask.inputs[1])
        # The approved facial illustration already contains the eye and nose shading.
        ink = nodes.new("ShaderNodeEmission"); links.new(tex.outputs["Color"], ink.inputs["Color"])
        blend = nodes.new("ShaderNodeMixShader")
        links.new(mask.outputs[0], blend.inputs[0]); links.new(original, blend.inputs[1])
        links.new(ink.outputs[0], blend.inputs[2]); links.new(blend.outputs[0], out.inputs["Surface"])
    mesh.update()


# ---------------------------------------------------------------------------------------------- stage 1: prep
def prep(src, work, scale):
    work.mkdir(parents=True, exist_ok=True)
    cid = src.name
    bpy.ops.wm.read_factory_settings(use_empty=True)
    W = (G2B @ IMP.inverted()).to_4x4()                    # importer space -> working space
    S = Matrix.Scale(scale, 4)
    body = join(import_meshes(src / f"{cid}_base.glb"), "body")
    body.data.transform(S @ W)
    if cid == "natsuko":
        correct_hiruma_face(body, scale, src / "reference-queue-square.png")
    body["layer"] = "body"
    for p in body.data.polygons:
        p.use_smooth = True
    # clothing: every part keeps its name as an integer attribute, then one mesh
    fit = json.loads((src / "clothing" / "fit.json").read_text())
    parts = list(fit["parts"])
    cloth_objs = import_meshes(src / "clothing" / f"{cid}_layered_outfit.glb")
    names = []
    for o in cloth_objs:
        nm = re.sub(r"\.\d+$", "", o.name)
        if nm not in parts:
            parts.append(nm)
        a = o.data.attributes.new("part", "INT", "POINT")
        a.data.foreach_set("value", [parts.index(nm)] * len(o.data.vertices))
        names.append(nm)
    clothes = join(cloth_objs, "clothes")
    clothes.data.transform(S @ W)
    clothes["layer"] = "clothes"
    clothes["parts"] = json.dumps(parts)
    for p in clothes.data.polygons:
        p.use_smooth = True
    # weapons: mesh data in the weapon's own glTF frame (grip at the origin, +Y to the tip, +Z front)
    wfit_path = src / "weapons" / "fit.json"
    wfit = json.loads(wfit_path.read_text()) if wfit_path.exists() else {}
    weapons = []
    for a in wfit.get("assets", []):
        objs = import_meshes(src / "weapons" / a["file"])
        if not objs:
            continue
        w = join(objs, "wpn_" + a["kind"])
        w.data.transform(IMP.inverted().to_4x4())
        w["layer"] = "weapon"
        w["asset"] = json.dumps(a)
        for p in w.data.polygons:
            p.use_smooth = True
        weapons.append(a["file"])
    pack_images()
    info = {"id": cid, "scale": scale, "parts": parts, "weapons": weapons,
            "palm": {s: list(G2B @ Vector(v) * scale) for s, v in wfit.get("reference_palm_m", {}).items()},
            "height_cm": fit.get("height_cm"),
            "body_tris": sum(len(p.vertices) - 2 for p in body.data.polygons),
            "cloth_tris": sum(len(p.vertices) - 2 for p in clothes.data.polygons)}
    # front view of the body alone for ViTPose (the figure faces +X: the camera looks back along -X)
    scene = bpy.context.scene
    f3.set_engine(scene, "BLENDER_WORKBENCH")
    scene.display.shading.light = "FLAT"
    scene.display.shading.color_type = "TEXTURE"
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = PREP_RES
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "Standard"
    for o in bpy.data.objects:
        o.hide_render = o is not body
    cam = f3.ortho_camera(scene, "view0", (0, 1, 0), (0, 0, 1), (0, 0, PREP_CZ), PREP_ORTHO)
    scene.render.filepath = str(work / "view_000.png")
    bpy.ops.render.render(write_still=True)
    bpy.data.objects.remove(cam)
    for o in bpy.data.objects:
        o.hide_render = False
    info.update(views=[{"angle": 0, "png": "view_000.png"}], res=PREP_RES, ortho=PREP_ORTHO, center_z=PREP_CZ)
    (work / "views.json").write_text(json.dumps(info, indent=1))
    bpy.ops.wm.save_as_mainfile(filepath=str(work / "prep.blend"), compress=True)
    log("prep", cid, info["body_tris"], "body tris,", info["cloth_tris"], "cloth tris,", len(weapons), "weapons")


# ---------------------------------------------------------------------------------------------- stage 2: rig
def weld(obj):
    bm = bmesh.new(); bm.from_mesh(obj.data)
    n = len(bm.verts)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(obj.data); bm.free()
    return n - len(obj.data.vertices)


def landmarks(body, info, det):
    """Rest joints of the A-pose body: ViTPose front-view joints lifted to the middle of the body behind them."""
    res, s, cz = info["res"], info["ortho"] / info["res"], info["center_z"]
    J2 = det["views"]["0"]
    bvh = BVHTree.FromObject(body, bpy.context.evaluated_depsgraph_get())
    P = f3.verts_world(body)
    J, conf = {}, {}
    for n, (u, v, c) in J2.items():
        y, z = (u - res / 2) * s, cz + (res / 2 - v) * s
        x = f3.lift(bvh, y, z)
        conf[n] = c
        J[n] = np.array([x if x is not None else 0.0, y, z])
    mid_y = np.mean([J[k][1] for k in ("lsho", "rsho", "lhip", "rhip")])
    for b in ("sho", "elb", "wri", "hip", "kne", "ank"):               # symmetrise about the midline
        l, r = J["l" + b], J["r" + b]
        w = abs(((l[1] - mid_y) - (r[1] - mid_y)) / 2)
        x, z = (l[0] + r[0]) / 2, (l[2] + r[2]) / 2
        J["l" + b], J["r" + b] = np.array([x, mid_y + w, z]), np.array([x, mid_y - w, z])
    shift = np.array([(J["lank"][0] + J["rank"][0]) / 2, mid_y, 0.0])
    J = {k: v - shift for k, v in J.items()}
    P = P - shift
    pel = (J["lhip"] + J["rhip"]) / 2
    sho = (J["lsho"] + J["rsho"]) / 2
    col = P[(np.abs(P[:, 1]) < 0.09) & (np.abs(P[:, 0] - sho[0]) < 0.25) & (P[:, 2] > sho[2])]
    top = np.array([sho[0], 0.0, float(col[:, 2].max()) if len(col) else sho[2] + 0.3])
    face = [n for n in ("nose", "leye", "reye") if conf.get(n, 0) > 0.4]
    if face:
        nose = np.mean([J[n] for n in face], 0)
        chin_z = nose[2] - 0.55 * (top[2] - nose[2])
    else:
        chin_z = sho[2] + 0.4 * (top[2] - sho[2])
    chin_z = float(np.clip(chin_z, sho[2] + 0.03, top[2] - 0.08))
    headp = np.array([sho[0] + 0.25 * (top[0] - sho[0]), 0.0, chin_z])
    top[0] = headp[0]
    L = {"pel": pel, "wst": pel + 0.35 * (sho - pel), "chs": pel + 0.68 * (sho - pel), "sho": sho, "hdp": headp, "top": top}
    for side, c in (("L", "l"), ("R", "r")):
        for b in ("sho", "elb", "wri", "hip", "kne", "ank"):
            L[b + "." + side] = J[c + b]
        L["cla." + side] = sho + 0.3 * (J[c + "sho"] - sho)
        L["hnd." + side] = J[c + "wri"] + (J[c + "wri"] - J[c + "elb"]) * 0.42
        foot = P[(np.abs(P[:, 1] - J[c + "ank"][1]) < 0.07) & (P[:, 2] < J[c + "ank"][2])]
        toe_x = float(foot[:, 0].max()) if len(foot) else J[c + "ank"][0] + 0.12
        L["toe." + side] = np.array([max(toe_x - 0.02, J[c + "ank"][0] + 0.06), J[c + "ank"][1], 0.03])
    return L, shift, conf


def build_armature(L):
    arm_data = bpy.data.armatures.new("rig")
    arm = bpy.data.objects.new("rig", arm_data)
    bpy.context.scene.collection.objects.link(arm)
    f3.activate(arm)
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
        b.roll, b.use_connect = 0, False
        if parent:
            b.parent = eb[parent]
    bpy.ops.object.mode_set(mode="OBJECT")
    return arm


def weights_of(obj):
    """(n_verts x n_BONES) weight matrix of an object's vertex groups."""
    W = np.zeros((len(obj.data.vertices), len(BONES)), np.float32)
    gi = {g.index: BONES.index(g.name) for g in obj.vertex_groups if g.name in BONES}
    for v in obj.data.vertices:
        for g in v.groups:
            j = gi.get(g.group)
            if j is not None:
                W[v.index, j] = g.weight
    return W


def set_weights(obj, W, limit=4):
    """Write a weight matrix as vertex groups (top `limit` bones per vertex, normalised; grouped adds)."""
    for g in list(obj.vertex_groups):
        obj.vertex_groups.remove(g)
    W = W.copy()
    if limit and W.shape[1] > limit:
        kth = np.partition(W, -limit, axis=1)[:, -limit][:, None]
        W[W < kth] = 0
    W[W < 0.01] = 0
    W /= np.maximum(W.sum(1, keepdims=True), 1e-9)
    Q = np.round(W * 200).astype(np.int32)
    for j, n in enumerate(BONES):
        g = obj.vertex_groups.new(name=n)
        col = Q[:, j]
        for q in np.unique(col[col > 0]):
            g.add(np.nonzero(col == q)[0].tolist(), float(q) / 200.0, "REPLACE")


def edges_of(obj):
    e = np.empty(len(obj.data.edges) * 2, np.int64)
    obj.data.edges.foreach_get("vertices", e)
    return e.reshape(-1, 2)


def smooth_weights(W, E, mask, iters=6, k=0.5):
    """Laplacian smoothing of weights over mesh edges, only where mask (cloth, not rigid parts)."""
    n = len(W)
    deg = np.zeros(n); np.add.at(deg, E[:, 0], 1); np.add.at(deg, E[:, 1], 1)
    for _ in range(iters):
        acc = np.zeros_like(W)
        np.add.at(acc, E[:, 0], W[E[:, 1]]); np.add.at(acc, E[:, 1], W[E[:, 0]])
        avg = acc / np.maximum(deg, 1)[:, None]
        Wn = W * (1 - k) + avg * k
        has = deg > 0
        W = np.where((mask & has)[:, None], Wn, W)
    return W


def seg_weights(P, segs, names, sigma=0.04):
    D = np.stack([f3.seg_dist(P, *segs[n]) for n in names], 1)
    Wl = np.exp(-((D - D.min(1, keepdims=True)) / sigma) ** 2)
    Wl[Wl < 0.03] = 0
    Wl /= Wl.sum(1, keepdims=True)
    out = np.zeros((len(P), len(BONES)), np.float32)
    for i, n in enumerate(names):
        out[:, BONES.index(n)] = Wl[:, i]
    return out


def transfer(body, Wb, P):
    """Body weights at the nearest body surface point for every point (barycentric over the nearest face)."""
    bvh = BVHTree.FromObject(body, bpy.context.evaluated_depsgraph_get())
    me = body.data
    me.calc_loop_triangles()
    tri = np.empty(len(me.loop_triangles) * 3, np.int64)
    me.loop_triangles.foreach_get("vertices", tri)
    tri = tri.reshape(-1, 3)
    tpoly = np.empty(len(me.loop_triangles), np.int64)
    me.loop_triangles.foreach_get("polygon_index", tpoly)
    BP = f3.verts_world(body)
    # BVH from an object reports polygon indices; map each polygon to its first loop triangle's vertices
    first = {}
    for t, p in enumerate(tpoly):
        first.setdefault(int(p), []).append(t)
    out = np.zeros((len(P), Wb.shape[1]), np.float32)
    dist = np.zeros(len(P), np.float32)
    for i, p in enumerate(P):
        loc, nrm, fi, d = bvh.find_nearest(Vector(p))
        if fi is None:
            continue
        dist[i] = d
        best = None
        for t in first.get(fi, ()):
            a, b, c = BP[tri[t]]
            bc = bary(np.array(loc), a, b, c)
            sc = -min(bc)
            if best is None or sc < best[0]:
                best = (sc, t, bc)
        _, t, bc = best
        bc = np.clip(bc, 0, 1); bc /= max(bc.sum(), 1e-9)
        out[i] = bc @ Wb[tri[t]]
    return out, dist


def bary(p, a, b, c):
    v0, v1, v2 = b - a, c - a, p - a
    d00, d01, d11, d20, d21 = v0 @ v0, v0 @ v1, v1 @ v1, v2 @ v0, v2 @ v1
    den = d00 * d11 - d01 * d01
    if abs(den) < 1e-14:
        return np.array([1.0, 0.0, 0.0])
    v = (d11 * d20 - d01 * d21) / den
    w = (d00 * d21 - d01 * d20) / den
    return np.array([1 - v - w, v, w])


def restrict(W, allowed):
    keep = np.zeros(len(BONES), bool)
    for n in allowed:
        keep[BONES.index(n)] = True
    R = W * keep
    return R, R.sum(1)


SKIRT = {"lower_robe", "short_over_skirt", "front_apron"}
RIGID = {"forearm_plate": ["forearm.{S}"], "upper_arm_plate": ["upper_arm.{S}", "shoulder.{S}"],
         "chest_plate": ["spine", "chest"], "back_plate": ["spine", "chest"],
         "front_waist_plate": ["hips", "thigh.{S}"], "rear_waist_plate": ["hips", "thigh.{S}"],
         "straw_hat": ["head"], "herb_satchel": ["hips", "spine", "thigh.{S}"], "notebook_pouch": ["hips", "spine"],
         "travel_pouch": ["hips", "spine"]}
FIXED = {"upper_arm_plate": {"upper_arm.{S}": 0.45, "shoulder.{S}": 0.35, "chest": 0.2}}
TORSO = ["hips", "spine", "chest", "neck", "shoulder.L", "shoulder.R", "upper_arm.L", "upper_arm.R"]


def section_rule(sec):
    """(kind, allowed bones with {S} for the section's side) for one clothing section of fit.json."""
    base = re.sub(r"^(left|right)_", "", sec)
    base = re.sub(r"_\d+$", "", base)
    if base in RIGID:
        return "rigid", RIGID[base]
    if base in SKIRT:
        return "skirt", ["hips", "spine"]
    if base == "sleeve":
        return "chain", ["shoulder.{S}", "upper_arm.{S}", "forearm.{S}", "hand.{S}"]
    if base == "forearm_wrap":
        return "chain", ["upper_arm.{S}", "forearm.{S}", "hand.{S}"]
    if base in ("jacket", "fur_mantle"):
        return "torso", TORSO
    if base == "obi":
        return "transfer", ["hips", "spine"]
    if base == "footwear":
        return "transfer", ["foot.{S}", "shin.{S}"]
    if base == "fitted_legging":
        return "transfer", ["hips", "thigh.{S}", "shin.{S}", "foot.{S}"]
    if base == "legging_gusset":
        return "transfer", ["hips", "thigh.L", "thigh.R"]
    return "transfer", BONES


def skirt_blend(P, L, Wt):
    """Cloth below the waist: hips + both thighs by the side it hangs on (a robe follows a kick partway, never
    tears down the middle the way per-leg weights do). Near the obi it keeps the transferred weights."""
    pel_z = L["pel"][2]
    knee_z = (L["kne.L"][2] + L["kne.R"][2]) / 2
    half = abs(L["hip.L"][1] - L["hip.R"][1]) / 2
    t = np.clip((pel_z + 0.02 - P[:, 2]) / max(1e-3, pel_z - knee_z), 0, 1.6)
    s = np.clip(0.5 + 0.5 * P[:, 1] / (1.2 * half), 0, 1)
    s = s * s * (3 - 2 * s)                                       # 1 = the anatomical left (+Y) side
    leg = np.minimum(0.85, 0.85 * t)
    mid = 1 - np.abs(2 * s - 1)                                  # 1 on the front / back centre line
    leg = leg * (1 - 0.5 * mid)                                  # the centre panel stays with the hips: a kick
    #                                                              lifts the robe's side, not a hard wedge
    S = np.zeros((len(P), len(BONES)), np.float32)
    S[:, BONES.index("hips")] = 1 - leg
    S[:, BONES.index("thigh.L")] = leg * s
    S[:, BONES.index("thigh.R")] = leg * (1 - s)
    m = np.clip(t / 0.3, 0, 1)[:, None]
    return Wt * (1 - m) + S * m


def bind_clothes(clothes, body, arm, L, parts, fit):
    secs = fit["parts"]
    part = np.empty(len(clothes.data.vertices), np.int32)
    clothes.data.attributes["part"].data.foreach_get("value", part)
    P = f3.verts_world(clothes)
    Wb = weights_of(body)
    log("transfer: nearest body weights for", len(P), "cloth verts")
    t0 = time.time()
    Wt, dist = transfer(body, Wb, P)
    log("  done in %.0fs" % (time.time() - t0))
    segs = f3.bone_segments(arm)
    W = np.zeros_like(Wt)
    soft = np.ones(len(P), bool)
    kinds = {}
    by_sec = {}
    for pi, pname in enumerate(parts):
        sec = secs.get(pname, {}).get("section", pname)
        by_sec.setdefault(sec, []).append(pi)
    for sec, pis in by_sec.items():
        idx = np.nonzero(np.isin(part, pis))[0]
        if not len(idx):
            continue
        side = "L" if P[idx, 1].mean() > 0 else "R"
        kind, allowed = section_rule(sec)
        allowed = [a.replace("{S}", side) for a in allowed]
        kinds[sec] = (kind, side)
        if kind == "chain":
            W[idx] = seg_weights(P[idx], segs, allowed, sigma=0.05)
            continue
        R, tot = restrict(Wt[idx], allowed)
        weak = tot < 0.35                                     # nearest skin belongs elsewhere: nearest allowed bone
        R[~weak] /= tot[~weak, None]
        if weak.any():
            R[weak] = seg_weights(P[idx][weak], segs, allowed)
        if kind in ("skirt", "torso"):
            below = P[idx, 2] < L["pel"][2] + 0.02
            if kind == "torso":                                # a jacket's skirts below the obi hang like the robe
                R[below] = skirt_blend(P[idx][below], L, R[below])
            else:
                R = skirt_blend(P[idx], L, R)
        if kind == "rigid":
            R[:] = R.mean(0)                                  # one weight set: the plate moves whole
            fixed = FIXED.get(re.sub(r"_\d+$", "", re.sub(r"^(left|right)_", "", sec)))
            if fixed:                                         # shoulder guards hang from the shoulder: a raised
                R[:] = 0                                      # arm lifts them only partway (never into the face)
                for b, w in fixed.items():
                    R[:, BONES.index(b.replace("{S}", side))] = w
            soft[idx] = False
        W[idx] = R
    E = edges_of(clothes)
    W = smooth_weights(W, E, soft, iters=8)
    set_weights(clothes, W)
    log("clothes bound:", {k: v[0] for k, v in kinds.items()})
    return kinds


def cover_mask(body, clothes, parts, fit, L):
    """Body verts hidden in the outfit pass: skin under clothes (ray along the normal hits cloth within 6 cm),
    eroded two rings so cuffs and collars keep the skin that may show when the limb turns. Skin under a robe
    or hakama stays from the knee down (a kicking shin shows below the hem)."""
    secs = fit["parts"]
    part = np.empty(len(clothes.data.vertices), np.int32)
    clothes.data.attributes["part"].data.foreach_get("value", part)
    bvh = BVHTree.FromObject(clothes, bpy.context.evaluated_depsgraph_get())
    me = clothes.data
    poly_part = np.empty(len(me.polygons), np.int32)
    first = np.empty(len(me.polygons), np.int64)
    me.polygons.foreach_get("loop_start", first)
    lv = np.empty(len(me.loops), np.int64); me.loops.foreach_get("vertex_index", lv)
    poly_part = part[lv[first]]
    skirt_parts = {i for i, n in enumerate(parts) if section_rule(secs.get(n, {}).get("section", n))[0] == "skirt"}
    body.data.update()
    P = f3.verts_world(body)
    N = np.empty(len(body.data.vertices) * 3); body.data.vertices.foreach_get("normal", N); N = N.reshape(-1, 3)
    knee_z = (L["kne.L"][2] + L["kne.R"][2]) / 2
    under = P[:, 2] < L["pel"][2] + 0.05                    # legs: a robe or hakama hangs well clear of them
    # skirt-only BVH: a leg inside the robe's tube is enclosed (horizontal rays all round hit the skirt)
    bm = bmesh.new(); bm.from_mesh(me); bm.faces.ensure_lookup_table()
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if int(poly_part[f.index]) not in skirt_parts], context="FACES")
    sk = BVHTree.FromBMesh(bm) if len(bm.faces) else None
    bm.free()
    dirs = [Vector((math.cos(a), math.sin(a), 0)) for a in np.linspace(0, 2 * math.pi, 8, endpoint=False)]
    cov = np.zeros(len(P), bool)                             # skin under any cloth
    shin = np.zeros(len(P), bool)                            # ... of which: below the knee, only under a skirt
    for i in range(len(P)):
        o = Vector(P[i] - N[i] * 0.004)
        hit = bvh.ray_cast(o, Vector(N[i]), 0.06)
        if hit[0] is not None:
            cov[i] = True
            continue
        if sk is not None and under[i]:
            c = Vector(P[i])
            if sum(1 for d in dirs if sk.ray_cast(c, d, 0.6)[0] is not None) >= 7:
                cov[i] = True
                shin[i] = P[i, 2] < knee_z - 0.07           # the kneecap stays hidden
    # never the head or hands
    head = P[:, 2] > L["sho"][2] + 0.06
    hands = np.zeros(len(P), bool)
    for s in SIDES:
        hands |= np.linalg.norm(P - L["wri." + s], axis=1) < 0.13
    cov &= ~head & ~hands
    E = edges_of(body)

    def erode(c):
        for _ in range(2):
            bad = np.zeros(len(P), bool)
            bad[E[:, 0][~c[E[:, 1]]]] = True; bad[E[:, 1][~c[E[:, 0]]]] = True
            c = c & ~bad
        return c
    for name, c in (("covered", erode(cov)), ("covered_legs_up", erode(cov & ~shin))):
        g = body.vertex_groups.get(name) or body.vertex_groups.new(name=name)
        g.add(np.nonzero(c)[0].tolist(), 1.0, "REPLACE")
        log("skin hidden under clothes (%s): %d / %d verts" % (name, c.sum(), len(P)))


def rigid_head(body, Wb, L):
    """The head never deforms: everything above the chin (face, skull, hair, headband) is 100 % head bone; the
    neck blends from its own weights to the head over the 5 cm under the chin."""
    P = f3.verts_world(body)
    chin = L["hdp"][2]
    h = np.clip((P[:, 2] - (chin - 0.05)) / 0.05, 0, 1)[:, None]
    H = np.zeros_like(Wb); H[:, BONES.index("head")] = 1
    log("rigid head: %d verts fully on the head bone" % int((h[:, 0] >= 1).sum()))
    return Wb * (1 - h) + H * h


def rig(work):
    bpy.ops.wm.open_mainfile(filepath=str(work / "prep.blend"))
    info = json.loads((work / "views.json").read_text())
    det = json.loads((work / "joints2d.json").read_text())
    src = Path(json.loads((work / "src.json").read_text())["src"])
    fit = json.loads((src / "clothing" / "fit.json").read_text())
    body = bpy.data.objects["body"]
    clothes = bpy.data.objects["clothes"]
    log("welded", weld(body), "seam verts on the body")
    L, shift, conf = landmarks(body, info, det)
    T = Matrix.Translation(-Vector(shift))
    body.data.transform(T)
    clothes.data.transform(T)
    arm = build_armature(L)
    proxy = f3.heat_proxy(body, arm, 0.009)
    f3.fill_unweighted(proxy, arm)
    for g in list(body.vertex_groups):
        body.vertex_groups.remove(g)
    for b in arm.data.bones:
        body.vertex_groups.new(name=b.name)
    dt = body.modifiers.new("weights", "DATA_TRANSFER")
    dt.object, dt.use_vert_data = proxy, True
    dt.data_types_verts = {"VGROUP_WEIGHTS"}
    dt.vert_mapping = "POLYINTERP_NEAREST"
    dt.layers_vgroup_select_src, dt.layers_vgroup_select_dst = "ALL", "NAME"
    f3.apply_mod(body, dt)
    f3.activate(body)
    bpy.ops.object.vertex_group_limit_total(group_select_mode="ALL", limit=4)
    bpy.ops.object.vertex_group_normalize_all(group_select_mode="ALL", lock_active=False)
    f3.fill_unweighted(body, arm)
    bpy.data.objects.remove(proxy)
    # smooth the body's own weights a little (bone heat on a voxel proxy leaves steps)
    Wb = weights_of(body)
    Wb = smooth_weights(Wb, edges_of(body), np.ones(len(Wb), bool), iters=3, k=0.4)
    Wb = rigid_head(body, Wb, L)
    set_weights(body, Wb)
    kinds = bind_clothes(clothes, body, arm, L, info["parts"], fit)
    cover_mask(body, clothes, info["parts"], fit, L)
    for o in (body, clothes):
        o.parent = arm
        am = o.modifiers.new("armature", "ARMATURE")
        am.object = arm
    for nm, grp in (("hide_covered", "covered"), ("hide_legs_up", "covered_legs_up")):
        mk = body.modifiers.new(nm, "MASK")          # grounded frames hide shins under a robe; kicks / jumps show them
        mk.vertex_group, mk.invert_vertex_group = grp, True
        body.modifiers.move(len(body.modifiers) - 1, 0)
    arm["rest"] = json.dumps({n: [float(x) for x in v] for n, v in L.items()})
    # glTF fit space -> working space for weapon matrices: x_work = B * s * x_gltf - shift
    s = info["scale"]
    Cw = Matrix.Translation(-Vector(shift)) @ Matrix.Scale(s, 4) @ G2B.to_4x4()
    arm["C"] = json.dumps([list(r) for r in Cw])
    palm = {k: list(Vector(v) - Vector(shift)) for k, v in info["palm"].items()}
    arm["palm"] = json.dumps(palm)
    P = f3.verts_world(body)
    meta = {"shift": [float(x) for x in shift], "height_m": float(P[:, 2].max()), "scale": s,
            "true_height_m": float(P[:, 2].max() / s), "joint_conf": conf, "sections": kinds,
            "rest": {n: [round(float(x), 4) for x in v] for n, v in L.items()}}
    (work / "rig_info.json").write_text(json.dumps(meta, indent=1))
    bpy.ops.wm.save_as_mainfile(filepath=str(work / "rigged.blend"), compress=True)
    log("rigged: height %.3f m in frame (true %.3f m)" % (meta["height_m"], meta["true_height_m"]))


# ---------------------------------------------------------------------------------------------- stage 3: render
def floor_clamp(obj, z0=0.004):
    """Geometry nodes after the armature: nothing goes below the floor (a robe hem pools on the ground in a crouch
    instead of sinking through it)."""
    ng = bpy.data.node_groups.get("floor_clamp")
    if ng is None:
        ng = bpy.data.node_groups.new("floor_clamp", "GeometryNodeTree")
        ng.interface.new_socket("Geometry", in_out="INPUT", socket_type="NodeSocketGeometry")
        ng.interface.new_socket("Geometry", in_out="OUTPUT", socket_type="NodeSocketGeometry")
        n = ng.nodes
        gi, go = n.new("NodeGroupInput"), n.new("NodeGroupOutput")
        sp, pos = n.new("GeometryNodeSetPosition"), n.new("GeometryNodeInputPosition")
        sep, comb, mx = n.new("ShaderNodeSeparateXYZ"), n.new("ShaderNodeCombineXYZ"), n.new("ShaderNodeMath")
        mx.operation = "MAXIMUM"
        mx.inputs[1].default_value = z0
        ng.links.new(pos.outputs[0], sep.inputs[0])
        ng.links.new(sep.outputs[0], comb.inputs[0]); ng.links.new(sep.outputs[1], comb.inputs[1])
        ng.links.new(sep.outputs[2], mx.inputs[0]); ng.links.new(mx.outputs[0], comb.inputs[2])
        ng.links.new(gi.outputs[0], sp.inputs["Geometry"]); ng.links.new(comb.outputs[0], sp.inputs["Position"])
        ng.links.new(sp.outputs[0], go.inputs[0])
    m = obj.modifiers.new("floor", "NODES")
    m.node_group = ng


def sun(scene, name, frm, energy, angle_deg):
    """A sun shining from direction `frm` (toward the figure)."""
    L = bpy.data.lights.new(name, "SUN")
    L.energy, L.angle = energy, math.radians(angle_deg)
    o = bpy.data.objects.new(name, L)
    scene.collection.objects.link(o)
    o.rotation_euler = Vector(frm).normalized().to_track_quat("Z", "Y").to_euler()
    return L


def setup_look(scene, objs, cam_back):
    """A faithful render of the user's models: their own GLB materials and 4K textures, untouched; soft key, fill
    and rim lights plus a cool ambient, like the user's lineup renders (Showdown-4K-outfits-front.png). No toon
    ramp, no outline."""
    for obj in objs:
        if obj.get("layer") == "clothes":
            floor_clamp(obj)
    back = Vector(cam_back).normalized()
    up = Vector((0, 0, 1))
    right = up.cross(back).normalized()                          # screen right
    key = sun(scene, "key", back + up * 0.75 + right * 0.45, 3.6, 12)
    sun(scene, "fill", back * 0.9 - right * 0.9 + up * 0.15, 1.1, 30).use_shadow = False
    sun(scene, "rim", -back + up * 0.6 + right * 0.2, 2.2, 8).use_shadow = False
    key.use_shadow = True
    w = scene.world or bpy.data.worlds.new("w")
    scene.world = w
    w.use_nodes = True
    bg = w.node_tree.nodes.get("Background")
    if bg:
        bg.inputs["Color"].default_value = (0.42, 0.45, 0.52, 1)
        bg.inputs["Strength"].default_value = 0.8
    f3.set_engine(scene, "BLENDER_EEVEE", "BLENDER_EEVEE_NEXT")
    ee = scene.eevee
    for attr, val in (("taa_render_samples", 32), ("use_shadows", True), ("shadow_ray_count", 2),
                      ("shadow_step_count", 8), ("use_gtao", True)):
        if hasattr(ee, attr):
            setattr(ee, attr, val)
    r = scene.render
    r.film_transparent, r.filter_size = True, 1.2
    r.resolution_x = r.resolution_y = f3.SIZE
    r.resolution_percentage = 100
    r.image_settings.file_format, r.image_settings.color_mode, r.image_settings.color_depth = "PNG", "RGBA", "8"
    scene.view_settings.view_transform, scene.view_settings.look = "Standard", "None"
    scene.view_settings.exposure, scene.view_settings.gamma = 0, 1


def smoothstep(e0, e1, x):
    t = min(1.0, max(0.0, (x - e0) / (e1 - e0)))
    return t * t * (3 - 2 * t)


class Poser(f3.Poser):
    face_az = None                                            # set by render(): the head's fixed azimuth
    face_pitch = FACE_PITCH                                   # deg: how far the face may look up / down
    """fighter3d.Poser with: wrist targets that can be overridden (a hand on the hilt of a sheathed sword, the
    support hand on the weapon's support grip), grounding blended in by foot height (no pop when a jump lands),
    and the bone transforms returned for the weapons."""

    def pose(self, fr, override=None):
        R, G = self.R, {}
        override = override or {}
        q = {k: Matrix(fr[k]) for k in ("Rh", "Rc", "Rhd", "Rfall")}
        slerp = lambda a, b, t: a.to_quaternion().slerp(b.to_quaternion(), t).to_matrix()
        Q = {"hips": q["Rh"], "spine": slerp(q["Rh"], q["Rc"], 0.5), "chest": q["Rc"],
             "neck": slerp(q["Rc"], q["Rhd"], 0.5), "head": q["Rhd"]}
        if self.face_az is not None:                          # the face toward the camera, like a 2D fighter
            f = Q["head"] @ Vector((1, 0, 0))
            if math.hypot(f.x, f.y) > 0.3:
                delta = (self.face_az - math.atan2(f.y, f.x) + math.pi) % (2 * math.pi) - math.pi
                Q["head"] = Matrix.Rotation(delta, 3, "Z") @ Q["head"]
                Q["chest"] = Matrix.Rotation(0.3 * delta, 3, "Z") @ Q["chest"]
                Q["spine"] = slerp(Q["hips"], Q["chest"], 0.5)
                Q["neck"] = slerp(Q["chest"], Q["head"], 0.5)
            f = Q["head"] @ Vector((1, 0, 0))                  # and level: at most FACE_PITCH up or down
            fh = Vector((f.x, f.y, 0))
            if fh.length > 0.2 and not fr.get("fallen"):
                elev = math.atan2(f.z, fh.length)
                lim = math.radians(self.face_pitch)
                if abs(elev) > lim:
                    d = math.copysign(lim, elev) - elev
                    Q["head"] = Matrix.Rotation(d, 3, fh.normalized().cross(Vector((0, 0, 1)))) @ Q["head"]
                    Q["neck"] = slerp(Q["chest"], Q["head"], 0.5)
        rig = {k: f3.V(v) for k, v in fr["pts"].items()}
        kz = R["pel"].z / fr["rest_pel_z"]
        pel_t = rig["pel"] * kz

        def xf(rot, pivot_rest, pivot_new):
            return Matrix.Translation(pivot_new) @ rot.to_4x4() @ Matrix.Translation(-pivot_rest)
        G["hips"] = xf(Q["hips"], R["pel"], pel_t)
        G["spine"] = xf(Q["spine"], R["wst"], G["hips"] @ R["wst"])
        G["chest"] = xf(Q["chest"], R["chs"], G["spine"] @ R["chs"])
        G["neck"] = xf(Q["neck"], R["sho"], G["chest"] @ R["sho"])
        G["head"] = xf(Q["head"], R["hdp"], G["neck"] @ R["hdp"])
        ground = fr["ground"]                                 # 1 = feet planted, 0 = airborne, between = landing
        order = [s for s in fr.get("arm_order", SIDES)]
        for limb in ("leg", "arm"):
            for s in (order if limb == "arm" else SIDES):
                if limb == "arm":
                    a, b, c, par, bones, k_rig = "sho", "elb", "wri", G["chest"], ("upper_arm", "forearm", "hand"), fr["rig_arm"]
                else:
                    a, b, c, par, bones, k_rig = "hip", "kne", "ank", G["hips"], ("thigh", "shin", "foot"), fr["rig_leg"]
                l1, l2 = self.len[limb + "." + s]
                root = par @ R[a + "." + s]
                k = (l1 + l2) / k_rig
                tgt = root + (rig[c + "." + s] - rig[a + "." + s]) * k
                if limb == "arm":
                    rel = tgt - root
                    ov = override.get(s)
                    if callable(ov):
                        ov = ov(G)
                    want = tgt if ov is None else tgt.lerp(ov[0], ov[1])
                    u_rest = Q["chest"] @ (R["wri." + s] - R["sho." + s]).normalized()
                    swing = u_rest.rotation_difference((want - root).normalized())
                    sh = Quaternion().slerp(swing, f3.SHOULDER_SHARE).to_matrix() @ Q["chest"]
                    G["shoulder." + s] = xf(sh, R["cla." + s], G["chest"] @ R["cla." + s])
                    root2 = G["shoulder." + s] @ R[a + "." + s]
                    tgt = root2 + rel if ov is None else (root2 + rel).lerp(ov[0], ov[1])
                    root = root2
                pole = root + (rig[b + "." + s] - rig[a + "." + s]) * k
                mid, end = f3.ik2(root, tgt, l1, l2, pole)
                up0, lo0 = self.rest_frames[limb + "." + s]
                bend0 = (Q["chest"] if limb == "arm" else Q["hips"]) @ Vector((1 if limb == "arm" else -1, 0, 0))
                up1, lo1 = f3.hinge_frames((mid - root).normalized(), (end - mid).normalized(), bend0)
                G[bones[0] + "." + s] = xf(up1 @ up0.transposed(), R[a + "." + s], root)
                G[bones[1] + "." + s] = xf(lo1 @ lo0.transposed(), R[b + "." + s], mid)
                end_rot = lo1 @ lo0.transposed()
                if limb == "leg":
                    toe0 = R["toe." + s] - R["ank." + s]
                    toe1 = end_rot @ toe0
                    flat = q["Rfall"] @ toe0
                    lam = 0.5 + 0.5 * ground
                    fix = toe1.rotation_difference(toe1.lerp(flat, lam)).to_matrix()
                    end_rot = fix @ end_rot
                G[bones[2] + "." + s] = xf(end_rot, R[c + "." + s], end)
            if limb == "leg" and ground > 0:                  # feet on the floor before the arms reach for anything
                low = min((G["shin." + s] @ R["ank." + s]).z for s in SIDES)
                Tz = Matrix.Translation((0, 0, (R["ank.L"].z - low) * ground))
                G = {n: Tz @ m for n, m in G.items()}
        pb = self.arm.pose.bones
        for bn in self.arm.data.bones:
            pose_arm = G[bn.name] @ bn.matrix_local
            if bn.parent:
                par_pose = G[bn.parent.name] @ bn.parent.matrix_local
                basis = (bn.parent.matrix_local.inverted() @ bn.matrix_local).inverted() @ par_pose.inverted() @ pose_arm
            else:
                basis = bn.matrix_local.inverted() @ pose_arm
            pb[bn.name].matrix_basis = basis
        return G


def frame_basis(y, away):
    """Orthonormal weapon basis: local +Y along y, local +Z toward `away` (perpendicular part)."""
    y = y.normalized()
    z = away - y * away.dot(y)
    if z.length < 1e-4:
        z = Vector((0, 0, 1)) - y * y.z
    z.normalize()
    x = y.cross(z).normalized()
    return Matrix((x, y, z)).transposed()


def lerp_matrix(A, B, t):
    la, ra, sa = A.decompose()
    lb, rb, sb = B.decompose()
    return Matrix.LocRotScale(la.lerp(lb, t), ra.slerp(rb, t), sa.lerp(sb, t))


def render(work, job_path, out):
    bpy.ops.wm.open_mainfile(filepath=str(work / "rigged.blend"))
    job = json.loads(Path(job_path).read_text())
    scene = bpy.context.scene
    body, clothes = bpy.data.objects["body"], bpy.data.objects["clothes"]
    arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    weapons = [o for o in bpy.data.objects if o.get("layer") == "weapon"]
    cam = f3.fight_camera(scene, job["yaw"])
    setup_look(scene, [body, clothes] + weapons, cam.matrix_world.to_3x3() @ Vector((0, 0, 1)))
    for o in bpy.data.objects:
        if o.type == "CAMERA" and o.name != "fight":
            bpy.data.objects.remove(o)
    to_cam = cam.matrix_world.to_3x3() @ Vector((0, 0, 1))          # camera +Z = toward the viewer
    C = Matrix(json.loads(arm["C"]))
    s = C.to_3x3().to_scale()[0]
    palm0 = {k: Vector(v) for k, v in json.loads(arm["palm"]).items()}
    poser = Poser(arm)
    cam_az = math.atan2(to_cam.y, to_cam.x)                     # the figure faces +X (azimuth 0)
    poser.face_pitch = job.get("face_pitch", FACE_PITCH)
    poser.face_az = cam_az - math.copysign(math.radians(job.get("face_off", FACE_OFF)), cam_az)
    R = poser.R
    W = {}
    for o in weapons:
        a = json.loads(o["asset"])
        W[a["kind"]] = (o, a)
    main = next((W[k] for k in W if W[k][1]["role"] == "primary"), None)
    saya = next((W[k] for k in W if W[k][1]["role"] == "scabbard"), None)
    jitte = next((W[k] for k in W if W[k][1]["role"] == "offhand"), None)
    carry = [W[k] for k in W if W[k][1]["role"] == "carry"]
    for k, (o, a) in W.items():                                       # thrown props are the engine's projectiles
        if a["role"] == "projectile":
            o.hide_render = True
    Sm = Matrix.Scale(s, 4)
    stow = C @ Matrix(main[1]["stowed_transform"]) if main and "stowed_transform" in main[1] else None
    hips0 = R["pel"]

    def palm_of(G, side):
        p0 = palm0.get(side, R["hnd." + side])
        return G["hand." + side] @ p0

    def wrist_for(G, side, grip):
        """Wrist target that puts this side's palm on `grip` (the palm sits beyond the wrist along the arm)."""
        p0 = palm0.get(side, R["hnd." + side])
        off = (p0 - R["wri." + side]).length
        shoulder = G["chest"] @ R["sho." + side]
        return grip + (shoulder - grip).normalized() * off

    out.mkdir(parents=True, exist_ok=True)
    (out / "outfit").mkdir(exist_ok=True)
    (out / "base").mkdir(exist_ok=True)
    masks = {k: body.modifiers.get(k) for k in ("hide_covered", "hide_legs_up")}
    heads = {}                                                  # frame -> head centre (px) + head size (px)
    t0 = time.time()
    for i, fr in enumerate(job["frames"]):
        hand = fr["hand"]                                   # 'L' / 'R': the weapon hand (anatomical)
        off = "R" if hand == "L" else "L"
        dvec = Vector(fr["d"])
        drawn = fr["drawn"]
        override = {}
        if main and stow is not None and drawn < 1:
            def hilt(G, dr=drawn):
                g = G["hips"] @ stow
                return (wrist_for(G, hand, g.to_translation()), 1 - dr)
            override[hand] = hilt
        grip_w = fr["gripW"] if main and fr["twohand"] else 0.0
        if grip_w > 0 and main:
            sup = main[1]["anchors_m"].get("support_grip")
            if sup:
                def support(G, sy=sup[1] * s, w=grip_w * drawn):
                    pm = palm_of(G, hand)
                    return (wrist_for(G, off, pm + dvec.normalized() * sy), w)
                override[off] = support
        fr["arm_order"] = [hand, off]
        G = poser.pose(fr, override)
        hc = G["head"] @ ((R["hdp"] + R["top"]) / 2)
        pc = world_to_camera_view(scene, cam, hc)
        heads[fr["name"]] = [round(pc.x * f3.SIZE, 1), round((1 - pc.y) * f3.SIZE, 1),
                             round((R["top"] - R["hdp"]).length * f3.PPM, 1)]
        # weapons
        if main:
            o, a = main
            pm = palm_of(G, hand)
            away = to_cam if a["kind"] == "yumi" else -to_cam
            Mh = Matrix.Translation(pm) @ frame_basis(dvec, away).to_4x4() @ Sm
            if stow is not None:
                o.matrix_world = lerp_matrix(G["hips"] @ stow, Mh, smoothstep(0.0, 1.0, drawn)) if drawn < 1 else Mh
            else:
                o.matrix_world = Mh
        if saya:
            o, a = saya
            o.matrix_world = G["hips"] @ C @ Matrix(a["display_transform"])
        if jitte:
            o, a = jitte
            fore = (G["forearm." + off] @ R["wri." + off]) - (G["forearm." + off] @ R["elb." + off])
            o.matrix_world = Matrix.Translation(palm_of(G, off)) @ frame_basis(fore, -to_cam).to_4x4() @ Sm
        for o, a in carry:
            o.matrix_world = G["chest"] @ C @ Matrix(a["display_transform"])
        # pass 1: the dressed fighter; pass 2: the body alone (shown where the clothes tear)
        clothes.hide_render = False
        legs_up = fr.get("legs_up", False)
        for k, m in masks.items():
            if m:
                m.show_render = (k == "hide_legs_up") == legs_up
        scene.render.filepath = str(out / "outfit" / fr["file"])
        bpy.ops.render.render(write_still=True)
        clothes.hide_render = True
        for m in masks.values():
            if m:
                m.show_render = False
        scene.render.filepath = str(out / "base" / fr["file"])
        bpy.ops.render.render(write_still=True)
        if i % 25 == 0:
            log("frame", i + 1, "/", len(job["frames"]), fr["name"], "%.0fs" % (time.time() - t0))
    old = json.loads((out / "heads.json").read_text()) if (out / "heads.json").exists() else {}
    old.update(heads)
    (out / "heads.json").write_text(json.dumps(old))
    log("rendered", len(job["frames"]), "frames x 2 layers in %.0fs" % (time.time() - t0))


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1:]
    mode = argv[0]
    if mode == "prep":
        prep(Path(argv[1]), Path(argv[2]), float(argv[3]))
    elif mode == "rig":
        rig(Path(argv[1]))
    elif mode == "render":
        render(Path(argv[1]), argv[2], Path(argv[3]))
    else:
        raise SystemExit("mode: prep | rig | render")
