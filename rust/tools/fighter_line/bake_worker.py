"""Local staged Hunyuan worker. Caller owns the heavy lock and one job folder.

Only run() submits. `py -B bake_worker.py --preflight` is GET-only. Use the
installed Comfy 3D interpreter with -E -B (Pillow and psutil); no model imports.
Use a new folder per version. An ambiguous submission is never automatically
retried. Inspect its recorded UUID on the server before retiring the folder.
"""

from ram_mode import reserve
import hashlib
import io
import json
import math
import os
import re
import struct
import tempfile
import time
from pathlib import Path
from urllib.parse import urlencode
from urllib.request import Request, urlopen
from uuid import UUID, uuid4

import psutil
from PIL import Image

PAINT_MODEL = Path("C:/AI/comfy-3d/app/models/diffusers/hunyuan3d-paint-v2-0")
GIB = 1 << 30
START_RAM = 10 * GIB
GUARD_RAM = 7 * GIB // 2


def _require(condition, message):
    if not condition:
        raise ValueError(message)


def _sha(data):
    return hashlib.sha256(data).hexdigest()


def _atomic(path, data):
    tmp = None
    try:
        with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as out:
            tmp = Path(out.name)
            out.write(data)
            out.flush()
            os.fsync(out.fileno())
        tmp.replace(path)
    finally:
        if tmp is not None:
            tmp.unlink(missing_ok=True)


def _save(path, document):
    _atomic(path, json.dumps(document, indent=2, sort_keys=True).encode())


def _load(path):
    return json.loads(path.read_bytes())


def _bytes(route, data=None, *, port=8189, content_type="application/json", timeout=15):
    req = Request(f"http://127.0.0.1:{port}/{route}", data=data, headers={"Content-Type": content_type})
    with urlopen(req, timeout=timeout) as response:
        return response.read()


def _api(route, data=None, *, port=8189):
    raw = _bytes(route, None if data is None else json.dumps(data).encode(), port=port)
    return json.loads(raw or b"{}")


def _view(record):
    return _bytes(
        "view?" + urlencode({k: record[k] for k in ("subfolder", "filename", "type")}), timeout=90
    )


def _upload(name, raw):
    boundary = uuid4().hex
    body = (
        (
            f'--{boundary}\r\nContent-Disposition: form-data; name="image"; filename="{name}"\r\n'
            "Content-Type: image/png\r\n\r\n"
        ).encode()
        + raw
        + f"\r\n--{boundary}--\r\n".encode()
    )
    record = json.loads(
        _bytes("upload/image", body, content_type="multipart/form-data; boundary=" + boundary)
    )
    _require(
        (record["name"], record["type"], record["subfolder"]) == (name, "input", ""),
        "unexpected uploaded plate",
    )
    _require(
        _view({"filename": name, "type": "input", "subfolder": ""}) == raw,
        "uploaded plate hash mismatch",
    )
    return name


def _available():
    return psutil.virtual_memory().available


def _queue(port):
    q = _api("queue", port=port)
    running, pending = q["queue_running"], q["queue_pending"]
    _require(isinstance(running, list) and isinstance(pending, list), "invalid queue response")
    return {r[1] for r in running}, {r[1] for r in pending}


def _idle():
    return all(not any(_queue(port)) for port in (8188, 8189))


def _can_start():
    if not _idle():
        raise RuntimeError("8188/8189 not idle")
    if _available() < reserve(START_RAM):
        raise RuntimeError("need 10 GiB available RAM before submission")


def _plate(raw):
    with Image.open(io.BytesIO(raw)) as img:
        _require(
            img.format == "PNG" and img.width == img.height and img.n_frames == 1,
            "expected a single square PNG plate",
        )
        _require("A" in img.getbands() or "transparency" in img.info, "plate has no transparency")
        alpha = img.convert("RGBA").getchannel("A")
        box = alpha.getbbox()
        _require(box and alpha.getextrema()[0] == 0, "blank or opaque plate")
        _require(
            box[0] > 0 and box[1] > 0 and box[2] < img.width and box[3] < img.height,
            "figure touches plate boundary",
        )


def _job(job):
    fighter = job.get("fighter")
    _require(
        isinstance(fighter, str) and re.fullmatch(r"[a-z][a-z0-9_-]*", fighter),
        "invalid lowercase fighter slug",
    )
    for k in ("seed", "item", "version"):
        _require(type(job.get(k)) is int, "invalid integer " + k)
    _require(0 <= job["seed"] < (1 << 64), "invalid seed")
    return {k: job[k] for k in ("fighter", "item", "version", "seed")}


def _node(class_type, **inputs):
    return {"class_type": class_type, "inputs": inputs}


def build_graph(stage, image, seed, prefix, source):
    """Pinned local recipe. No mutable template, upstream scripts or model donors."""
    graph = {"1": _node("LoadImage", image=image)}
    if stage == "shape":
        graph.update(
            {
                "2": _node("InvertMask", mask=["1", 1]),
                "3": _node(
                    "Hy3DModelLoader",
                    model="hunyuan3d-dit-v2-0-fp16.safetensors",
                    attention_mode="sdpa",
                    cublas_ops=False,
                ),
                "4": _node(
                    "Hy3DGenerateMesh",
                    pipeline=["3", 0],
                    image=["1", 0],
                    mask=["2", 0],
                    guidance_scale=5.5,
                    steps=30,
                    seed=seed,
                    scheduler="FlowMatchEulerDiscreteScheduler",
                    force_offload=False,
                ),
                "5": _node(
                    "Hy3DVAEDecode",
                    vae=["3", 1],
                    latents=["4", 0],
                    box_v=1.01,
                    octree_resolution=384,
                    num_chunks=2048,
                    mc_level=0.0,
                    mc_algo="mc",
                    enable_flash_vdm=True,
                    force_offload=True,
                ),
                "6": _node(
                    "Hy3DPostprocessMesh",
                    trimesh=["5", 0],
                    remove_floaters=True,
                    remove_degenerate_faces=True,
                    reduce_faces=True,
                    max_facenum=80000,
                    smooth_normals=False,
                ),
                "20": _node("TravelerSaveMesh", trimesh=["6", 0], filename_prefix=prefix),
            }
        )
    elif stage == "paint":
        graph.update(
            {
                "6": _node("Hy3DLoadMesh", glb_path=str(source)),
                "7": _node("Hy3DMeshUVWrap", trimesh=["6", 0]),
                "8": _node(
                    "Hy3DRenderMultiView",
                    trimesh=["7", 0],
                    render_size=512,
                    texture_size=4096,
                    normal_space="world",
                    camera_config=["14", 0],
                ),
                "9": _node("DownloadAndLoadHy3DPaintModel", model="hunyuan3d-paint-v2-0"),
                "10": _node(
                    "Hy3DSampleMultiView",
                    pipeline=["9", 0],
                    ref_image=["1", 0],
                    normal_maps=["8", 0],
                    position_maps=["8", 1],
                    view_size=512,
                    steps=20,
                    seed=seed,
                    denoise_strength=1.0,
                    camera_config=["14", 0],
                ),
                "11": _node(
                    "Hy3DBakeFromMultiview", images=["10", 0], renderer=["8", 2], camera_config=["14", 0]
                ),
                "12": _node(
                    "CV2InpaintTexture",
                    texture=["11", 0],
                    mask=["11", 1],
                    inpaint_radius=3,
                    inpaint_method="telea",
                ),
                "13": _node("Hy3DApplyTexture", texture=["12", 0], renderer=["11", 2]),
                "14": _node(
                    "Hy3DCameraConfig",
                    camera_azimuths="0,90,180,270,0,180",
                    camera_elevations="0,0,0,0,90,-90",
                    view_weights="1,0.1,0.5,0.1,0.05,0.05",
                    camera_distance=1.45,
                    ortho_scale=1.2,
                ),
                "20": _node("TravelerSaveMesh", trimesh=["13", 0], filename_prefix=prefix),
                "21": _node("SaveImage", images=["10", 0], filename_prefix=prefix + "_views"),
            }
        )
    else:
        raise ValueError("stage must be shape or paint")
    return graph


def _check_schema(graph, schema=None, *, placeholder=False):
    """Validate socket types, required fields, models, enums and scalar limits."""
    if schema is None:
        schema = _api("object_info")
    for node in graph.values():
        cls, inputs = node["class_type"], node["inputs"]
        fields = schema[cls]["input"]
        required = fields.get("required", {})
        specs = {**required, **fields.get("optional", {})}
        _require(required.keys() <= inputs.keys() <= specs.keys(), f"{cls}: installed inputs differ")
        for key, value in inputs.items():
            spec = specs[key]
            kind = spec[0]
            options = spec[1] if len(spec) > 1 else {}
            if isinstance(value, list):
                source, index = value
                outputs = schema[graph[source]["class_type"]]["output"]
                ok = type(index) is int and 0 <= index < len(outputs) and outputs[index] == kind
            elif isinstance(kind, list):
                ok = value in kind or (placeholder and cls == "LoadImage" and key == "image")
            else:
                ok = {
                    "STRING": isinstance(value, str),
                    "BOOLEAN": type(value) is bool,
                    "FLOAT": type(value) in (int, float),
                    "INT": type(value) is int,
                }.get(kind, False)
                if ok and type(value) in (int, float):
                    ok = options.get("min", value) <= value <= options.get("max", value)
            _require(ok, f"{cls}.{key}: incompatible with installed schema")


def preflight():
    """Read-only; no uploads, frees, interrupts or prompts."""
    schema = _api("object_info")
    counts = {}
    for stage in ("shape", "paint"):
        graph = build_graph(stage, "plate.png", 1, "Line34/preflight", Path("shape.glb").resolve())
        _check_schema(graph, schema, placeholder=True)
        counts[stage] = len(graph)
    return {"validated_nodes": counts, "idle": _idle()}


def _verify_glb(raw, stage):
    """Verify the narrow, indexed, packed GLB 2.0 format emitted by TravelerSaveMesh."""
    _require(len(raw) >= 28 and raw[:4] == b"glTF", "invalid GLB header")
    version, total, n, kind = struct.unpack_from("<4I", raw, 4)
    _require(
        version == 2 and total == len(raw) and kind == 0x4E4F534A and 28 + n <= total,
        "bad GLB length or version",
    )
    doc = json.loads(raw[20 : 20 + n])
    size, kind = struct.unpack_from("<I4s", raw, 20 + n)
    binary = memoryview(raw)[28 + n :]
    _require(kind == b"BIN\0" and size == len(binary), "bad GLB binary")
    (buf,) = doc["buffers"]
    _require("uri" not in buf and 0 <= size - buf["byteLength"] <= 3, "external or malformed GLB buffer")

    def view(index):
        v = doc["bufferViews"][index]
        start = v.get("byteOffset", 0)
        length = v["byteLength"]
        _require(
            v["buffer"] == 0 and start >= 0 and length > 0 and start + length <= buf["byteLength"],
            "bad GLB buffer view",
        )
        return binary[start : start + length]

    def accessor(index, kind, formats):
        a = doc["accessors"][index]
        fmt = struct.Struct("<" + formats[a["componentType"]])
        start = a.get("byteOffset", 0)
        count = a["count"]
        data = view(a["bufferView"])
        stride = doc["bufferViews"][a["bufferView"]].get("byteStride", fmt.size)
        _require(
            a["type"] == kind
            and 0 < count <= (3 * 240000 if kind == 'SCALAR' else 240000)
            and stride >= fmt.size
            and start >= 0
            and start + (count - 1) * stride + fmt.size <= len(data),
            "invalid mesh accessor",
        )
        return [fmt.unpack_from(data, start + i * stride) for i in range(count)]

    (mesh,) = doc["meshes"]
    (prim,) = mesh["primitives"]
    attrs = prim["attributes"]
    _require(
        [node["mesh"] for node in doc["nodes"] if "mesh" in node] == [0] and prim.get("mode", 4) == 4,
        "expected one triangle mesh instance",
    )
    vertices = accessor(attrs["POSITION"], "VEC3", {5126: "3f"})
    indices = [i for (i,) in accessor(prim["indices"], "SCALAR", {5121: "B", 5123: "H", 5125: "I"})]
    _require(
        len(indices) % 3 == 0
        and max(indices) < len(vertices)
        and all(math.isfinite(x) for v in vertices for x in v),
        "invalid mesh triangles",
    )
    if stage == "shape":
        # Connectivity by vertex index, not just number of glTF mesh records.
        parents = list(range(len(vertices)))

        def root(i):
            while parents[i] != i:
                parents[i] = parents[parents[i]]
                i = parents[i]
            return i

        for a, b, c in zip(*[iter(indices)] * 3):
            base = root(a)
            parents[root(b)] = base
            parents[root(c)] = base
        _require(len({root(i) for i in indices}) == 1, "disconnected shape: expected one body")
    else:
        _require("TEXCOORD_0" in attrs, "missing UVs")
        uv = accessor(attrs["TEXCOORD_0"], "VEC2", {5126: "2f"})
        _require(
            len(uv) == len(vertices) and all(math.isfinite(x) for p in uv for x in p),
            "missing or invalid UVs",
        )
        tex = doc["materials"][prim["material"]]["pbrMetallicRoughness"]["baseColorTexture"]
        image = doc["images"][doc["textures"][tex["index"]]["source"]]
        _require(tex.get("texCoord", 0) == 0 and "uri" not in image, "base color not embedded on UV0")
        with Image.open(io.BytesIO(view(image["bufferView"]))) as atlas:
            _require(atlas.size == (4096, 4096), "expected 4096 atlas")
            atlas.load()


def _check_files(folder, receipt):
    files = receipt.get("files", {})
    stage = receipt["identity"]["stage"]
    expected = {stage + ".glb"} | ({f"view-{i}.png" for i in range(1, 7)} if stage == "paint" else set())
    _require(set(files) == expected, "incomplete artifact receipt")
    for name, digest in files.items():
        path = folder / name
        _require(path.is_file() and _sha(path.read_bytes()) == digest, name + " SHA mismatch")


def _history(pid, state, receipt):
    deadline = time.monotonic() + 2 * 3600
    absent = 0
    while True:
        try:
            h = _api("history/" + pid).get(pid)
            if h is not None:
                return h
            running, pending = _queue(8189)
        except TimeoutError:
            if time.monotonic() >= deadline:
                raise
            time.sleep(0.35)
            continue
        if pid not in running | pending:
            absent += 1
            if absent >= 4:
                if state.get("guard_tripped"):
                    _release(receipt, state)
                raise RuntimeError(
                    f"{pid} absent from queue and history; reconcile before retry, not resubmitting"
                )
        else:
            absent = 0
        if _available() < reserve(GUARD_RAM) or state.get("guard_tripped"):
            if not state.get("guard_tripped"):
                state["guard_tripped"] = True
                _save(receipt, state)
            if pid in running:
                _api("interrupt", {"prompt_id": pid})
            elif pid in pending:
                _api("queue", {"delete": [pid]})
        if time.monotonic() >= deadline:
            raise TimeoutError(f"waiting for {pid}; resume this folder")
        time.sleep(0.35)


def _record_ok(record, prefix, ext):
    subfolder, name = prefix.rsplit("/", 1)
    _require(
        record["type"] == "output"
        and record["subfolder"].replace("\\", "/") == subfolder
        and re.fullmatch(re.escape(name) + r"_\d+_\." + ext, record["filename"]),
        "unexpected history output path",
    )


def _collect(graph, h, stage, folder):
    outputs = h["outputs"]
    prefix = graph["20"]["inputs"]["filename_prefix"]
    (record,) = outputs["20"]["files"]
    _record_ok(record, prefix, "glb")
    raw = _view(record)
    _verify_glb(raw, stage)
    files = {}
    if stage == "paint":
        views = outputs["21"]["images"]
        _require(
            len(views) == 6 and len({v["filename"] for v in views}) == 6, "expected six distinct views"
        )
        for i, record in enumerate(views, 1):
            _record_ok(record, prefix + "_views", "png")
            png = _view(record)
            with Image.open(io.BytesIO(png)) as image:
                _require(image.format == "PNG" and image.size == (512, 512), "invalid paint view")
                image.load()
            name = f"view-{i}.png"
            _atomic(folder / name, png)
            files[name] = _sha(png)
    name = stage + ".glb"
    _atomic(folder / name, raw)
    files[name] = _sha(raw)
    return files


def _release(receipt, state):
    if not state.get("freed") and _idle():
        _api("free", {"unload_models": True, "free_memory": True})
        state["freed"] = True
        _save(receipt, state)


def run(stage: str, job: dict, folder: Path) -> Path:
    """Run/resume under the caller's heavy lock. Never submit a second time in this folder."""
    _require(stage in ("shape", "paint"), "invalid stage")
    job = _job(job)
    folder = Path(folder).resolve()
    plate = folder / "plate.png"
    raw = plate.read_bytes()
    _plate(raw)
    identity = {"stage": stage, "job": job, "plate_sha256": _sha(raw)}
    source = folder / "shape.glb"
    target = folder / (stage + ".glb")
    receipt = folder / (stage + "-receipt.json")
    if stage == "paint":
        sr = folder / "shape-receipt.json"
        _require(sr.is_file(), "missing fresh shape receipt")
        shape = _load(sr)
        _require(shape["identity"] == dict(identity, stage="shape"), "shape lineage mismatch")
        _check_files(folder, shape)
        identity["shape_sha256"] = shape["files"]["shape.glb"]
        identity["shape_prompt_id"] = shape["prompt_id"]
    if receipt.exists():
        state = _load(receipt)
        _require(state["identity"] == identity, "job, plate or shape lineage changed")
        if "files" in state:
            _check_files(folder, state)
            _release(receipt, state)
            return target
    else:
        _require(
            not (folder / (stage + "-history.json")).exists()
            and not (folder / (stage + ".id")).exists(),
            "orphaned stage evidence without receipt; reconcile before submitting",
        )
        _require(
            not target.exists() and (stage != "shape" or not list(folder.glob("*.glb"))),
            "untracked mesh in stage folder",
        )
        if stage == "paint" and not (
            (PAINT_MODEL / "unet").is_dir() and (PAINT_MODEL / "model_index.json").is_file()
        ):
            raise RuntimeError("local paint model missing; refusing automatic download")
        _can_start()
        pid = str(uuid4())
        tag = f"{job['fighter']}_{job['item']}_v{job['version']}_{stage}_{pid}"
        name = _upload(tag + "_" + identity["plate_sha256"] + ".png", raw)
        graph = build_graph(stage, name, job["seed"], "Line34/" + tag, source)
        _check_schema(graph)
        _save(folder / (stage + "-graph.json"), graph)
        _can_start()
        _require(plate.read_bytes() == raw, "approved plate changed before submission")
        if stage == "paint":
            _check_files(folder, shape)
        state = {"identity": identity, "prompt_id": pid, "graph": graph}
        # Comfy accepts client-generated UUIDs. Journal BEFORE the only POST, so
        # a lost reply or process death cannot turn a resume into a duplicate.
        _save(receipt, state)
        reply = _api("prompt", {"prompt": graph, "prompt_id": pid, "client_id": pid})
        _require(reply.get("prompt_id") == pid, "server did not honor preallocated prompt ID")
    pid = state["prompt_id"]
    _require(str(UUID(pid)) == pid, "malformed prompt ID")
    graph = state["graph"]
    history_path = folder / (stage + "-history.json")
    h = _load(history_path) if history_path.exists() else _history(pid, state, receipt)
    _require(h["prompt"][1:3] == [pid, graph], "history does not match submitted graph and ID")
    _save(history_path, h)
    try:
        status = h["status"]
        if (
            state.get("guard_tripped")
            or status["status_str"] != "success"
            or status["completed"] is not True
        ):
            raise RuntimeError(f"{stage} {pid} failed; see {history_path}")
        forbidden = {"4", "5", "6"} if stage == "shape" else {"6", "7", "8", "10", "11", "12", "13"}
        for event, detail in status.get("messages", []):
            if event == "execution_cached":
                _require(
                    not forbidden.intersection(detail["nodes"]), "unexpected cached geometry or bake"
                )
        if stage == "paint":
            _check_files(folder, shape)
        _require(plate.read_bytes() == raw, "approved plate changed during bake")
        state["files"] = _collect(graph, h, stage, folder)
        _save(receipt, state)
        _check_files(folder, state)
    finally:
        _release(receipt, state)
    return target


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description="Read-only Line34 worker schema preflight")
    parser.add_argument("--preflight", action="store_true", required=True)
    parser.parse_args()
    print(json.dumps(preflight(), indent=2))
