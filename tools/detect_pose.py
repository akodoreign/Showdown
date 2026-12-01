"""Find the joints on every fighter's baseline image with ViTPose (COCO-17), for tools/cutout.py.

Runs in the comfy-3d venv (torch + transformers):
  C:\\AI\\comfy-3d\\venv\\Scripts\\python.exe -I tools/detect_pose.py <root> [ids...]
Writes art/sprites/<id>/joints.json: {name: [x, y, score]} in baseline pixel space.
"""
import json
import sys
from pathlib import Path

import numpy as np
import torch
from PIL import Image
from transformers import AutoProcessor, VitPoseForPoseEstimation

NAMES = ["nose", "leye", "reye", "lear", "rear", "lsho", "rsho", "lelb", "relb", "lwri", "rwri",
         "lhip", "rhip", "lkne", "rkne", "lank", "rank"]


def main():
    root = Path(sys.argv[1])
    ids = sys.argv[2:] or [p.name for p in (root / "art" / "sprites").iterdir() if (p / "baseline.png").exists()]
    proc = AutoProcessor.from_pretrained("usyd-community/vitpose-plus-large")
    model = VitPoseForPoseEstimation.from_pretrained("usyd-community/vitpose-plus-large").to("cuda")
    for cid in ids:
        im = Image.open(root / "art" / "sprites" / cid / "baseline.png").convert("RGBA")
        a = np.asarray(im)[..., 3]
        ys, xs = np.nonzero(a > 128)
        x0, y0, x1, y1 = xs.min(), ys.min(), xs.max(), ys.max()
        pad = 0.05 * (y1 - y0)
        box = [[x0 - pad, y0 - pad, (x1 - x0) + 2 * pad, (y1 - y0) + 2 * pad]]    # COCO xywh
        flat = Image.new("RGB", im.size, (255, 255, 255)); flat.paste(im, mask=im.split()[3])
        inp = proc(flat, boxes=[box], return_tensors="pt").to("cuda")
        with torch.no_grad():
            out = model(**inp, dataset_index=torch.tensor([0], device="cuda"))
        res = proc.post_process_pose_estimation(out, boxes=[box])[0][0]
        kp, sc = res["keypoints"].cpu().numpy(), res["scores"].cpu().numpy()
        j = {n: [float(kp[i][0]), float(kp[i][1]), float(sc[i])] for i, n in enumerate(NAMES)}
        (root / "art" / "sprites" / cid / "joints.json").write_text(json.dumps(j, indent=1))
        print(cid, "min score", round(float(sc.min()), 2), flush=True)


if __name__ == "__main__":
    main()
