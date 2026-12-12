"""Shared Iron Box cue, sample-accurate at 48 kHz and 24 fps."""
import wave
import numpy as np
from pathlib import Path

SAMPLES_PER_FRAME = 2000
IMPACT_FRAME = 41


def source(root: Path) -> Path:
    path = root / 'art/wan/flashbacks/iron_rework/layers/heartbeat.wav'
    with wave.open(str(path), 'rb') as wav:
        if wav.getparams()[:4] != (1, 2, 48000, 97*SAMPLES_PER_FRAME):
            raise ValueError('Heartbeat format changed')
        samples = np.frombuffer(wav.readframes(wav.getnframes()), '<i2').astype(float)
        if round(np.argmax(abs(samples))/SAMPLES_PER_FRAME) != IMPACT_FRAME:
            raise ValueError('Recheck the Iron Box impact frame')
    return path
