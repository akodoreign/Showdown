"""Opt in per worker; restore reserves when the local launcher resumes."""
import os
from pathlib import Path
import psutil
PAUSE=Path('C:/AI/basalt-ada-v072/autostart.disabled')

def active():
    return any(any(tag in (p.info['name'] or '').lower() for tag in ('basalt','qwen','llama-server')) for p in psutil.process_iter(['name']))

def reserve(normal):
    if os.getenv('SHOWDOWN_QWEN_PAUSED')=='1' and PAUSE.is_file():
        try:
            if not active(): return 0
        except (OSError,psutil.Error): pass
    return normal
