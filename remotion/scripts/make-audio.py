"""Synthesize a sleek 20s 48kHz stereo Vice synthwave bed with subtle UI click ticks."""
from __future__ import annotations

import math
from pathlib import Path
import struct
import wave

SR = 48000
DUR = 20.0
N = int(SR * DUR)

# Warm Vice chord progression at 120 BPM (4s per chord = 2 bars each, last bar resolves)
# D minor 9 -> Bb maj 7 -> F maj 9 -> C add 9 -> D minor 9
CHORDS = [
    (0.0, 4.0, [146.83, 174.61, 220.00, 261.63, 329.63], 73.42),   # Dm9, bass D2
    (4.0, 8.0, [116.54, 174.61, 220.00, 293.66], 58.27),            # Bbmaj7, bass Bb1
    (8.0, 12.0, [174.61, 220.00, 261.63, 329.63, 392.00], 87.31),   # Fmaj9, bass F2
    (12.0, 16.0, [130.81, 196.00, 246.94, 293.66, 329.63], 65.41),  # Cadd9/maj, bass C2
    (16.0, 20.0, [146.83, 220.00, 261.63, 329.63], 73.42),          # Dm9 resolve
]

# UI tick timestamps aligned to Remotion scene cuts & active row/toggle animations
UI_TICKS = [
    (2.75, 1080.0, 0.09),   # [W] wallpaper cycle
    (4.20, 880.0, 0.13),    # Switch to PORTS
    (5.80, 1240.0, 0.08),   # Step to VODKA
    (8.80, 880.0, 0.13),    # Switch to SESSIONS
    (13.00, 880.0, 0.13),   # Switch to SETTINGS
    (14.50, 1380.0, 0.10),  # Toggle Off -> On
    (16.60, 620.0, 0.14),   # Return to PLAY finale
]

TWO_PI = 2.0 * math.pi


def smoothstep(edge0: float, edge1: float, x: float) -> float:
    t = max(0.0, min(1.0, (x - edge0) / max(1e-6, edge1 - edge0)))
    return t * t * (3.0 - 2.0 * t)


def soft_saw(phase: float) -> float:
    # Band-limited warm saw approximation using first 4 harmonics
    return (
        math.sin(phase)
        + 0.42 * math.sin(2.0 * phase)
        + 0.20 * math.sin(3.0 * phase)
        + 0.10 * math.sin(4.0 * phase)
    ) * 0.62


def main() -> None:
    out_path = Path(__file__).resolve().parent.parent / "public" / "audio" / "ocean_theme.wav"
    out_path.parent.mkdir(parents=True, exist_ok=True)

    left = [0.0] * N
    right = [0.0] * N

    # 1. Lush detuned Vice pad + warm sub bass + gentle 120 BPM sidechain pulse
    for i in range(N):
        t = i / SR
        master_env = smoothstep(0.0, 1.4, t) * (1.0 - smoothstep(18.0, 20.0, t))
        # Subtle 120 BPM (0.5s beat) breathing pulse
        beat_pos = (t % 0.5) / 0.5
        pulse = 0.78 + 0.22 * smoothstep(0.0, 0.22, beat_pos)

        pad_l = 0.0
        pad_r = 0.0
        bass = 0.0

        for start, end, freqs, root_bass in CHORDS:
            if t < start - 0.5 or t > end + 0.6:
                continue
            env = smoothstep(start - 0.45, start + 0.55, t) * (1.0 - smoothstep(end - 0.55, end + 0.55, t))
            if env <= 0.0001:
                continue
            scale = env / len(freqs)
            for idx, f in enumerate(freqs):
                # Wide stereo detune chorus
                detune_l = 1.0 - 0.0038 + 0.0012 * math.sin(TWO_PI * (0.21 + 0.07 * idx) * t)
                detune_r = 1.0 + 0.0038 - 0.0012 * math.sin(TWO_PI * (0.19 + 0.06 * idx) * t)
                ph_l = TWO_PI * f * detune_l * t + idx * 0.7
                ph_r = TWO_PI * f * detune_r * t + idx * 1.1
                w = 0.16 * (1.0 - 0.12 * idx)
                pad_l += soft_saw(ph_l) * scale * w
                pad_r += soft_saw(ph_r) * scale * w
            # Warm sub-bass with gentle octave eighth-note arpeggio shimmer
            bass_env = env * pulse
            bass += (
                0.24 * math.sin(TWO_PI * root_bass * t)
                + 0.06 * math.sin(TWO_PI * root_bass * 2.0 * t)
            ) * bass_env

        # Gentle shimmering 8th-note synthwave bell pulse during middle showcase (4.2s - 16.6s)
        arp_env = smoothstep(3.8, 4.8, t) * (1.0 - smoothstep(16.0, 17.2, t))
        if arp_env > 0.001:
            step = int(t / 0.25)
            local = (t % 0.25) / 0.25
            pluck = math.exp(-local * 11.0) * smoothstep(0.0, 0.015, local)
            chord_idx = min(len(CHORDS) - 1, int(t / 4.0))
            freqs = CHORDS[chord_idx][2]
            arp_f = freqs[step % len(freqs)] * 2.0
            arp_val = math.sin(TWO_PI * arp_f * t) * pluck * arp_env * 0.032
            pan = 0.5 + 0.35 * math.sin(step * 1.3)
            pad_l += arp_val * (1.0 - pan * 0.5)
            pad_r += arp_val * (0.5 + pan * 0.5)

        left[i] = (pad_l + bass) * master_env
        right[i] = (pad_r + bass) * master_env

    # 2. Gentle single-pole lowpass warmth pass
    lp_l = 0.0
    lp_r = 0.0
    alpha = 0.11
    for i in range(N):
        lp_l += alpha * (left[i] - lp_l)
        lp_r += alpha * (right[i] - lp_r)
        left[i] = lp_l
        right[i] = lp_r

    # 3. Soft UI click/chime ticks on transitions (added after lowpass so they stay crisp)
    for ts, freq, amp in UI_TICKS:
        start_i = int(ts * SR)
        dur_i = int(0.095 * SR)
        for j in range(dur_i):
            idx = start_i + j
            if idx >= N:
                break
            lt = j / SR
            env = math.exp(-lt * 48.0) * smoothstep(0.0, 0.003, lt)
            tick = (math.sin(TWO_PI * freq * lt) + 0.35 * math.sin(TWO_PI * freq * 1.5 * lt)) * env * amp
            left[idx] += tick
            right[idx] += tick

    # 4. Soft clip / normalize to comfortable -2 dBFS peak
    peak = max(max(abs(x) for x in left), max(abs(x) for x in right), 1e-6)
    gain = min(0.80 / peak, 1.4)

    buf = bytearray(N * 4)
    for i in range(N):
        l = max(-1.0, min(1.0, math.tanh(left[i] * gain)))
        r = max(-1.0, min(1.0, math.tanh(right[i] * gain)))
        struct.pack_into("<hh", buf, i * 4, int(l * 32767), int(r * 32767))

    with wave.open(str(out_path), "wb") as wf:
        wf.setnchannels(2)
        wf.setsampwidth(2)
        wf.setframerate(SR)
        wf.writeframes(buf)

    print(f"Wrote {out_path} ({out_path.stat().st_size // 1024} KB, {DUR:.1f}s @ {SR}Hz stereo)")


if __name__ == "__main__":
    main()
