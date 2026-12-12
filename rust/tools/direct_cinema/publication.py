"""Validate paths and publish only fully built, verified cinema groups."""
from contextlib import contextmanager
from pathlib import Path
import re
import shutil
import tempfile


def checked(root, path):
    root = root.resolve(strict=True)
    if not path.is_relative_to(root) or '..' in path.parts or path.resolve() != path:
        raise ValueError(f'Untrusted cinema path: {path}')
    return path


def source_path(root, relative):
    if not isinstance(relative,str) or not relative or ':' in relative or '\\' in relative:
        raise ValueError('Expected a relative asset path')
    rel=Path(relative)
    reserved=r'(?i)(con|prn|aux|nul|com[0-9¹²³]|lpt[0-9¹²³])(?:\..*)?'
    if rel.anchor or any(part in ('','.','..') or part.endswith((' ','.')) or re.fullmatch(reserved,part) for part in relative.split('/')):
        raise ValueError('Unsafe asset path')
    base=Path(root).resolve(strict=True)
    return checked(base,base/rel)


def shot_name(value):
    if not isinstance(value,str) or not re.fullmatch('[a-z][a-z0-9]*(_[a-z0-9]+)+', value):
        raise ValueError('Invalid shot identifier')
    return value


@contextmanager
def batch(root, destination, receipt):
    checked(root, destination).mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent, prefix='.cinema-') as tmp:
        work = Path(tmp)
        yield work
        files = sorted(work.iterdir(), key=lambda f: f.name == receipt)
        if not files or files[-1].name != receipt:
            raise ValueError('Missing batch receipt')
        saved = work/'previous'
        saved.mkdir()
        for src in files:
            target = checked(root, destination/src.name)
            if not src.is_file() or src.is_symlink():
                raise ValueError(src)
            if target.exists():
                shutil.copy2(target, saved/src.name)
        published = []
        try:
            for src in files:
                target = destination/src.name
                src.replace(target)
                published.append(target)
        except BaseException:
            for target in reversed(published):
                prior = saved/target.name
                if prior.exists():
                    prior.replace(target)
                else:
                    target.unlink()
            raise
