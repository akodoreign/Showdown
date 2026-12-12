"""Offline worker tests. Never contact a Comfy server or run a model."""

import unittest
from pathlib import Path

import bake_worker as worker


class GraphTests(unittest.TestCase):
    def test_separate_stages_with_explicit_shape_budget_and_six_paint_views(self):
        path = Path("test-job/shape.glb").resolve()
        shape = worker.build_graph("shape", "approved.png", 72, "test/output", path)
        paint = worker.build_graph("paint", "approved.png", 72, "test/output", path)
        self.assertEqual(set(shape), {"1", "2", "3", "4", "5", "6", "20"})
        self.assertEqual(shape["4"]["inputs"]["seed"], 72)
        self.assertEqual(shape["6"]["inputs"]["max_facenum"], 80000)
        self.assertEqual(shape["20"]["inputs"]["trimesh"], ["6", 0])
        self.assertNotIn("Hy3DGenerateMesh", [n["class_type"] for n in paint.values()])
        self.assertEqual(paint["6"]["inputs"]["glb_path"], str(path))
        self.assertEqual(paint["7"]["inputs"]["trimesh"], ["6", 0])
        self.assertEqual(paint["8"]["inputs"]["trimesh"], ["7", 0])
        self.assertEqual(paint["8"]["inputs"]["texture_size"], 4096)
        camera = paint["8"]["inputs"]["camera_config"]
        self.assertEqual(len(paint[camera[0]]["inputs"]["camera_azimuths"].split(",")), 6)
        self.assertEqual(paint["10"]["inputs"]["camera_config"], camera)
        self.assertEqual(paint["11"]["inputs"]["camera_config"], camera)
        self.assertEqual(paint["10"]["inputs"]["seed"], 72)
        self.assertEqual(paint["21"]["inputs"]["images"], ["10", 0])
        self.assertEqual(paint["20"]["inputs"]["trimesh"], ["13", 0])


import io
import json
import struct
import tempfile
from contextlib import ExitStack
from unittest.mock import patch

from PIL import Image


def glb(painted=False, disconnected=False, atlas=4096, repeats=1):
    # A real indexed tetrahedron; no production geometry or GPU fixtures.
    verts = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)]
    faces = [0, 1, 2, 0, 3, 1, 1, 3, 2, 2, 3, 0] * repeats
    if disconnected:
        verts += [(x + 5, y, z) for x, y, z in verts]
        faces += [n + 4 for n in faces]
    binary = bytearray()
    views = []
    acc = []

    def view(data):
        binary.extend(b"\0" * (-len(binary) % 4))
        views.append({"buffer": 0, "byteOffset": len(binary), "byteLength": len(data)})
        binary.extend(data)
        return len(views) - 1

    def accessor(fmt, rows, component, kind):
        idx = view(b"".join(struct.pack("<" + fmt, *row) for row in rows))
        acc.append({"bufferView": idx, "componentType": component, "type": kind, "count": len(rows)})
        return len(acc) - 1

    pos = accessor("3f", verts, 5126, "VEC3")
    inds = accessor("H", [(i,) for i in faces], 5123, "SCALAR")
    prim = {"indices": inds, "attributes": {"POSITION": pos}, "mode": 4}
    doc = {
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [prim]}],
        "bufferViews": views,
        "accessors": acc,
    }
    if painted:
        prim["attributes"]["TEXCOORD_0"] = accessor("2f", [(x, y) for x, y, z in verts], 5126, "VEC2")
        prim["material"] = 0
        png = io.BytesIO()
        Image.new("L", (atlas, atlas)).save(png, format="PNG")
        idx = view(png.getvalue())
        doc.update(
            images=[{"bufferView": idx, "mimeType": "image/png"}],
            textures=[{"source": 0}],
            materials=[{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}],
        )
    doc["buffers"] = [{"byteLength": len(binary)}]
    binary.extend(b"\0" * (-len(binary) % 4))
    header = json.dumps(doc).encode()
    header += b" " * (-len(header) % 4)
    return (
        struct.pack("<4sIIII", b"glTF", 2, 28 + len(header) + len(binary), len(header), 0x4E4F534A)
        + header
        + struct.pack("<I4s", len(binary), b"BIN\0")
        + binary
    )


class RunTests(unittest.TestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)
        self.folder = Path(stack.enter_context(tempfile.TemporaryDirectory()))
        self.job = {"fighter": "natsuko", "item": 1, "version": 1, "seed": 123}
        model = self.folder / "model"
        (model / "unet").mkdir(parents=True)
        (model / "model_index.json").write_text("{}")
        stack.enter_context(patch.object(worker, "PAINT_MODEL", model))
        plate = Image.new("RGBA", (16, 16))
        plate.paste((15, 42, 98, 255), (4, 2, 12, 14))
        plate.save(self.folder / "plate.png")
        self.submitted = {}
        self.running = []
        self.pending = []
        self.other = []
        self.calls = []
        self.lost = False
        self.fail = False
        self.views = 6

        def api(route, data=None, *, port=8189):
            self.calls.append((port, route, data))
            if route == "queue":
                return {
                    "queue_running": self.running if port == 8189 else self.other,
                    "queue_pending": self.pending if port == 8189 else [],
                }
            if route == "prompt":
                self.submitted[data["prompt_id"]] = data["prompt"]
                if self.lost:
                    raise TimeoutError("lost response after acceptance")
                return {"prompt_id": data["prompt_id"]}
            if route.startswith("history/"):
                pid = route.split("/")[1]
                g = self.submitted[pid]
                prefix = g["20"]["inputs"]["filename_prefix"]
                parent, name = prefix.rsplit("/", 1)
                f = lambda suffix: {"type": "output", "subfolder": parent, "filename": name + suffix}
                outputs = {"20": {"files": [f("_00001_.glb")]}}
                if "21" in g:
                    outputs["21"] = {"images": [f(f"_views_{n:05}_.png") for n in range(self.views)]}
                return {
                    pid: {
                        "prompt": [1, pid, g],
                        "status": {
                            "status_str": "error" if self.fail else "success",
                            "completed": not self.fail,
                            "messages": [],
                        },
                        "outputs": outputs,
                    }
                }
            if route == "free":
                return {}
            raise AssertionError("unexpected route " + route)

        self.api = stack.enter_context(patch.object(worker, "_api", side_effect=api))
        stack.enter_context(patch.object(worker, "_upload", side_effect=lambda name, raw: name))
        stack.enter_context(patch.object(worker, "_check_schema"))
        self.ram = stack.enter_context(patch.object(worker, "_available", return_value=12 * 2**30))

        def view(record):
            if record["filename"].endswith(".png"):
                buf = io.BytesIO()
                Image.new("RGB", (512, 512)).save(buf, format="PNG")
                return buf.getvalue()
            return glb("paint" in record["filename"])

        stack.enter_context(patch.object(worker, "_view", side_effect=view))

    def run_stage(self, stage):
        return worker.run(stage, self.job, self.folder)

    def test_shape_and_paint_resume_once_with_lineage(self):
        self.assertEqual(self.run_stage("shape"), self.folder / "shape.glb")
        self.run_stage("shape")
        self.assertEqual(self.run_stage("paint"), self.folder / "paint.glb")
        self.run_stage("paint")
        self.assertEqual(len(self.submitted), 2)
        self.assertEqual(sum(r == "free" for _, r, _ in self.calls), 2)
        self.assertEqual(len(list(self.folder.rglob("view-*.png"))), 6)
        (self.folder / "shape.glb").write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "hash|SHA"):
            self.run_stage("paint")

    def test_lost_submit_response_never_duplicates(self):
        self.lost = True
        with self.assertRaises(TimeoutError):
            self.run_stage("shape")
        self.run_stage("shape")
        self.assertEqual(len(self.submitted), 1)

    def test_refuse_untracked_mesh_or_missing_provenance(self):
        (self.folder / "shape.glb").write_bytes(glb())
        for stage in ("paint", "shape"):
            with self.assertRaises(ValueError):
                self.run_stage(stage)
        self.assertFalse(self.submitted)

    def test_changed_seed_cannot_resume(self):
        self.run_stage("shape")
        self.job["seed"] += 1
        with self.assertRaises(ValueError):
            self.run_stage("shape")
        self.assertEqual(len(self.submitted), 1)

    def test_busy_peer_or_low_start_ram(self):
        self.other = [[0, "other"]]
        with self.assertRaises(RuntimeError):
            self.run_stage("shape")
        self.other = []
        self.ram.return_value = 10 * 2**30 - 1
        with self.assertRaises(RuntimeError):
            self.run_stage("shape")
        self.assertFalse(self.submitted)
        self.assertFalse(any(r == "free" for _, r, _ in self.calls))

    def test_slow_history_does_not_drop_lease(self):
        with patch.object(worker, '_api', side_effect=[TimeoutError(), {'same': {'ok':True}}]) as api:
            self.assertEqual(worker._history('same', {}, None), {'ok':True})
            self.assertEqual([c.args for c in api.call_args_list], [('history/same',)] * 2)

    def test_failed_history_does_not_publish_and_frees_idle(self):
        self.fail = True
        with self.assertRaises(RuntimeError):
            self.run_stage("shape")
        self.assertFalse((self.folder / "shape.glb").exists())
        self.assertTrue(any(r == "free" for _, r, _ in self.calls))

    def test_reject_incomplete_view_batch(self):
        self.run_stage("shape")
        self.views = 5
        with self.assertRaises(ValueError):
            self.run_stage("paint")
        self.assertFalse((self.folder / "paint.glb").exists())

    def test_missing_local_paint_model_never_starts_download(self):
        self.run_stage("shape")
        with (
            patch.object(worker, "PAINT_MODEL", self.folder / "missing", create=True),
            self.assertRaisesRegex(RuntimeError, "paint model"),
        ):
            self.run_stage("paint")
        self.assertEqual(len(self.submitted), 1)

    def test_orphaned_history_prevents_new_submission(self):
        (self.folder / "shape-history.json").write_text("{}")
        with self.assertRaisesRegex(ValueError, "orphan|receipt"):
            self.run_stage("shape")
        self.assertFalse(self.submitted)

    def test_never_free_while_other_instance_is_busy(self):
        original = self.api.side_effect

        def busy(route, data=None, *, port=8189):
            result = original(route, data, port=port)
            if route.startswith("history/"):
                self.other = [[0, "foreign"]]
            return result

        self.api.side_effect = busy
        self.run_stage("shape")
        self.assertFalse(any(r == "free" for _, r, _ in self.calls))
        self.other = []
        self.run_stage("shape")
        self.assertTrue(any(r == "free" for _, r, _ in self.calls))

    def test_guard_only_interrupts_owned_running_prompt(self):
        original = self.api.side_effect
        targeted = []

        def pressure(route, data=None, *, port=8189):
            if route.startswith("history/") and not targeted:
                pid = route.split("/")[1]
                self.running = [[0, "foreign"], [1, pid]]
                self.ram.return_value = worker.GUARD_RAM - 1
                return {}
            if route == "interrupt":
                targeted.append(data)
                self.running = []
                return {}
            return original(route, data, port=port)

        self.api.side_effect = pressure
        with patch.object(worker.time, "sleep"), self.assertRaises(RuntimeError):
            self.run_stage("shape")
        self.assertEqual(targeted, [{"prompt_id": next(iter(self.submitted))}])
        self.assertFalse((self.folder / "shape.glb").exists())

    def test_targeted_pending_cancellation_frees_idle_without_history(self):
        original = self.api.side_effect
        cancelled = []

        def pressure(route, data=None, *, port=8189):
            if route.startswith("history/"):
                pid = route.split("/")[1]
                self.pending = [] if cancelled else [[0, pid]]
                self.ram.return_value = worker.GUARD_RAM - 1
                return {}
            if route == "queue" and data:
                cancelled.append(data)
                self.pending = []
                return {}
            return original(route, data, port=port)

        self.api.side_effect = pressure
        with patch.object(worker.time, "sleep"), self.assertRaises(RuntimeError):
            self.run_stage("shape")
        self.assertEqual(cancelled, [{"delete": [next(iter(self.submitted))]}])
        self.assertTrue(any(r == "free" for _, r, _ in self.calls))

    def test_invalid_job_and_plate_never_submit(self):
        self.job["fighter"] = "../Other"
        with self.assertRaises(ValueError):
            self.run_stage("shape")
        self.job["fighter"] = "other"
        Image.new("RGB", (16, 16)).save(self.folder / "plate.png")
        with self.assertRaises(ValueError):
            self.run_stage("shape")
        self.assertFalse(self.submitted)


class ProductTests(unittest.TestCase):
    def test_detail_index_budget(self):
        import bake_worker
        bake_worker._verify_glb(glb(repeats=60000), 'shape')
        with self.assertRaisesRegex(ValueError, 'invalid mesh accessor'):
            bake_worker._verify_glb(glb(repeats=60001), 'shape')

    def test_validate_body_and_bound_atlas(self):
        worker._verify_glb(glb(), "shape")
        worker._verify_glb(glb(True), "paint")
        for data, stage in [
            (glb(disconnected=True), "shape"),
            (glb(True, atlas=32), "paint"),
            (glb(), "paint"),
            (b"glTF", "shape"),
        ]:
            with self.assertRaises(ValueError):
                worker._verify_glb(data, stage)


if __name__ == "__main__":
    unittest.main()
