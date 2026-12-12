"""Compatibility entry point for the original, CPU-rendered Steppe animation."""
from pathlib import Path
import subprocess
import sys

if __name__ == '__main__':
    tools = Path(__file__).resolve().parents[3] / 'rust/tools/direct_cinema'
    subprocess.run([sys.executable, "-B", tools / "render.py", "steppe"], check=True)
    subprocess.run([sys.executable, "-B", tools / "steppe.py"], check=True)
