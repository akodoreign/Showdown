"""Where heavy generation works: a temp folder on the fast, idle E: NVMe drive (the user's choice), moved into
fightinggame/art/ on C: when a stage is done (finish()). Override with the SHOWDOWN_WORK environment variable."""
import os
import shutil
from pathlib import Path

WORK = Path(os.environ.get("SHOWDOWN_WORK", r"E:\showdown_work"))
ART = Path(__file__).resolve().parent.parent / "art"


def stage(name):
    """The working folder for one stage (ref3d, mesh3d, render3d), created on E:."""
    p = WORK / name
    p.mkdir(parents=True, exist_ok=True)
    return p


def finish(name):
    """Move a finished stage from E: into art/<name> on C: (files already there are replaced)."""
    src, dst = WORK / name, ART / name
    if not src.exists():
        return dst
    dst.mkdir(parents=True, exist_ok=True)
    for f in src.rglob("*"):
        if f.is_file():
            t = dst / f.relative_to(src)
            t.parent.mkdir(parents=True, exist_ok=True)
            shutil.move(str(f), str(t))
    shutil.rmtree(src, ignore_errors=True)
    return dst
