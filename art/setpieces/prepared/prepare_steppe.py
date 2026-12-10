"""Rebuild the Steppe loop candidates and their receipt using CPU-only ffmpeg.

    python art/setpieces/prepared/prepare_steppe.py

Inputs are read-only. Frame ranges are zero-based and end-exclusive.
"""

import hashlib
import json
import math
import struct
import subprocess
from pathlib import Path

OUT = Path(__file__).resolve().parent
SETPIECES = OUT.parent
FPS = 24
# The raw grass seam measured much larger than its adjacent frames. Blend it
# across the wrap as well, rather than treating the Wan prompt as proof.
# The hawk enters near frame 32 by localized dark contrast against the sky;
# start at frame 52 where the moving shape has cleared the horizon.
LOOPS = (
    ("grass", "steppe_grass_loop.mp4", 0, 97, 20, "grass loop candidate"),
    ("hawk", "steppe_hawk_loop.mp4", 52, 97, 8, "hawk motion; overlap may ghost"),
    ("banners", "steppe_cloud_camp_loop.mp4", 0, 97, 12, "cloud/camp only; no banner motion"),
)


def run(*args):
    return subprocess.run(args, cwd=SETPIECES, check=True, stdout=subprocess.PIPE).stdout


def digest(path):
    with (SETPIECES / path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def probe(path):
    args = [
        "ffprobe", "-v", "error", "-count_frames", "-select_streams", "v:0",
        "-show_entries", "stream=codec_name,pix_fmt,width,height,avg_frame_rate,time_base,duration,duration_ts,nb_read_frames",
        "-of", "json", path,
    ]
    return {"argv": args, **json.loads(run(*args))}


def seam_frames(path, width, height, start, end):
    indices = (start, start + 1, end - 2, end - 1)
    select = "+".join(f"eq(n,{index})" for index in indices)
    data = run(
        "ffmpeg", "-nostdin", "-v", "error", "-i", path, "-map", "0:v:0",
        "-vf", f"select='{select}'", "-fps_mode", "passthrough", "-frames:v", "4",
        "-pix_fmt", "gray", "-f", "rawvideo", "pipe:1",
    )
    stride = width * height
    if len(data) != len(indices) * stride:
        raise ValueError(f"{path}: could not decode seam frames {indices}")
    view = memoryview(data)
    return [view[i : i + stride] for i in range(0, len(data), stride)]


def delta(a, b):
    return sum(abs(x - y) for x, y in zip(a, b)) / len(a)


def seam(frames):
    # An endpoint metric alone doesn't establish smooth motion. Compare it to
    # the two adjacent frame changes, and keep the full-frame luma scope clear.
    return {
        "last_to_first": round(delta(frames[-1], frames[0]), 5),
        "penultimate_to_last": round(delta(frames[-2], frames[-1]), 5),
        "first_to_second": round(delta(frames[0], frames[1]), 5),
    }


def filtergraph(start, end, overlap):
    def trim(lo, hi):
        return f"trim=start_frame={lo}:end_frame={hi},setpts=PTS-STARTPTS"

    if not overlap:
        return f"[0:v]{trim(start, end)}[out]"
    return (
        "[0:v]split=3[body][tail][head];"
        f"[body]{trim(start + overlap, end - overlap)}[middle];"
        f"[tail]{trim(end - overlap, end)}[a];"
        f"[head]{trim(start, start + overlap)}[b];"
        f"[a][b]blend=all_expr='A+(B-A)*clip(T*{FPS}/{overlap - 1},0,1)'[wrap];"
        "[middle][wrap]concat=n=2:v=1:a=0[out]"
    )


def prepare_loop(kind, filename, start, end, overlap, use):
    source = f"wan/steppe/clips/steppe_{kind}_00001_.mp4"
    output = f"prepared/{filename}"
    original_hash = digest(source)
    source_probe = probe(source)
    [info] = source_probe["streams"]
    width, height, count = (int(info[k]) for k in ("width", "height", "nb_read_frames"))
    if info["avg_frame_rate"] != f"{FPS}/1" or not 0 <= start < end <= count:
        raise ValueError(f"unexpected source format or trim range: {source}")
    params = [
        "ffmpeg", "-nostdin", "-v", "error", "-y", "-i", source, "-filter_complex",
        filtergraph(start, end, overlap), "-map", "[out]", "-an", "-c:v", "libx264",
        "-preset", "medium", "-crf", "16", "-pix_fmt", "yuv420p", "-r", str(FPS),
        "-movie_timescale", "24000", "-video_track_timescale", "24000",
        "-movflags", "+faststart", output,
    ]
    run(*params)
    output_probe = probe(output)
    [result] = output_probe["streams"]
    frames = end - start - overlap
    if (result["width"], result["height"], result["avg_frame_rate"], int(result["nb_read_frames"])) != (
        width, height, f"{FPS}/1", frames
    ) or not math.isclose(float(result["duration"]), frames / FPS, abs_tol=1e-6):
        raise ValueError(f"unexpected derivative format: {output}: {result}")
    source_frames = seam_frames(source, width, height, start, end)
    output_frames = seam_frames(output, width, height, 0, frames)
    if digest(source) != original_hash:
        raise ValueError(f"source changed during preparation: {source}")
    return {
        "source": source,
        "source_sha256": original_hash,
        "output": output,
        "output_sha256": digest(output),
        "intended_use": use,
        "params": {"source_frame_start": start, "source_frame_end_exclusive": end, "wrap_crossfade_frames": overlap, "argv": params},
        "source_ffprobe": source_probe,
        "output_ffprobe": output_probe,
        "validation": {
            "metric": "full-frame decoded gray8 mean absolute difference (0–255)",
            "source_trim": seam(source_frames),
            "output": seam(output_frames),
            "visual_review": "not performed; seam numbers are not motion or alpha-mask approval",
        },
    }


def inspect_persimmon():
    path = "meshes/setpiece_persimmon_horse_00001_.glb"
    payload = (SETPIECES / path).read_bytes()
    magic, version, length, json_size, json_type = struct.unpack_from("<4sIII4s", payload)
    if (magic, version, length, json_type) != (b"glTF", 2, len(payload), b"JSON"):
        raise ValueError("invalid Persimmon GLB header")
    bin_offset = 20 + json_size
    doc = json.loads(payload[20:bin_offset])
    bin_size, bin_type = struct.unpack_from("<I4s", payload, bin_offset)
    [buffer] = doc["buffers"]
    if (bin_type != b"BIN\0" or bin_offset + 8 + bin_size != length
            or not 0 <= bin_size - buffer["byteLength"] <= 3):
        raise ValueError("invalid Persimmon BIN chunk")
    [node] = doc["nodes"]
    if node["mesh"] != 0 or any(k in node for k in ("matrix", "translation", "rotation", "scale")):
        raise ValueError("Persimmon node transforms require a world-space bounds check")
    [mesh] = doc["meshes"]
    [primitive] = mesh["primitives"]
    accessors, views = doc["accessors"], doc["bufferViews"]
    semantic = primitive["attributes"]
    position, indices, uv = (accessors[i] for i in (semantic["POSITION"], primitive["indices"], semantic["TEXCOORD_0"]))
    sizes = {5123: 2, 5125: 4, 5126: 4}
    widths = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}
    for accessor in accessors:
        view = views[accessor["bufferView"]]
        stride = sizes[accessor["componentType"]] * widths[accessor["type"]]
        byte_start = accessor.get("byteOffset", 0)
        byte_end = byte_start + (accessor["count"] - 1) * view.get("byteStride", stride) + stride
        if not (view["buffer"] == 0 and 0 <= byte_start < byte_end <= view["byteLength"]
                and view.get("byteOffset", 0) + view["byteLength"] <= buffer["byteLength"]):
            raise ValueError("Persimmon accessor exceeds its buffer view")
    lo, hi = position["min"], position["max"]
    if (primitive.get("mode", 4) != 4 or indices["count"] % 3 != 0
            or not 0 <= indices["min"][0] <= indices["max"][0] < position["count"]
            or uv["count"] != position["count"]
            or len(lo) != 3 or len(hi) != 3
            or not all(math.isfinite(a) and math.isfinite(b) and a < b for a, b in zip(lo, hi))
            or not 0 <= primitive["material"] < len(doc["materials"])):
        raise ValueError("invalid Persimmon mesh, index range, bounds, UV count or material")
    return {
        "source": path,
        "source_sha256": hashlib.sha256(payload).hexdigest(),
        "glb_version": version,
        "glb_bytes": length,
        "mesh_count": len(doc["meshes"]),
        "primitive_count": len(mesh["primitives"]),
        "skin_count": len(doc.get("skins", [])),
        "animation_count": len(doc.get("animations", [])),
        "material_count": len(doc["materials"]),
        "embedded_image_count": sum("bufferView" in image for image in doc.get("images", [])),
        "accessor_count": len(accessors),
        "accessors": {"POSITION": position, "TEXCOORD_0": uv, "indices": indices},
        "node_has_transform": False,
        "bounds_xyz_gltf_units": {"min": lo, "max": hi, "dimensions": [b - a for a, b in zip(lo, hi)]},
        "triangle_count": indices["count"] // 3,
        "notes": "JSON/BIN-header sanity only; rigid mesh, rebase and rescale for placement; source unchanged",
    }


def main():
    manifest = {
        "schema_version": 1,
        "path_base": "art/setpieces",
        "ffmpeg_version": run("ffmpeg", "-version").decode().splitlines()[0],
        "ffprobe_version": run("ffprobe", "-version").decode().splitlines()[0],
        "persimmon": inspect_persimmon(),
        "loops": [prepare_loop(*spec) for spec in LOOPS],
    }
    output = OUT / "manifest.json"
    output.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    for loop in manifest["loops"]:
        print(loop["output"], loop["output_ffprobe"]["streams"][0], loop["validation"], flush=True)


if __name__ == "__main__":
    main()
