#!/usr/bin/env python3
"""Packs `kemar/compact.zip` into `kemar.bin`, which the engine embeds (`set.rs`).

Run it from anywhere; it needs numpy. For each measured direction it

1. evens out the set's average response over the sphere (diffuse-field equalisation),
   so the dummy head's own ear canal is not added to the listener's,
2. extends the bass: below 200 Hz both ears take the near ear's level at 200 to 300 Hz,
   since a head does almost nothing down there and the measured roll-off is the
   measuring speaker's and microphone's,
3. keeps the magnitude as a minimum-phase filter, which two neighbours blend without
   combing, and
4. keeps the time the sound takes to reach each ear apart, as a delay.

Layout, little-endian: u32 taps, u32 sample rate, u32 responses, u32 rings, f32 scale;
per response two f32 delays (samples, left then right) and two runs of `taps` i16; per
ring (bottom to top) f32 elevation, u32 count, and per entry, by azimuth: u16 degrees
clockwise from ahead, u16 response, u16 whether the two ears swap.
"""
import io
import pathlib
import struct
import wave
import zipfile

import numpy as np

HERE = pathlib.Path(__file__).parent
TAPS, RATE, N, UP = 128, 44100, 1024, 16
# The equalisation is held flat outside this band and never boosts or cuts past this.
EQ_BAND, EQ_LIMIT_DB = (150.0, 16000.0), 15.0
# Flat up to the first, the measured response from the second, a raised cosine between.
BASS_BLEND, BASS_LEVEL = (200.0, 400.0), (200.0, 300.0)


def measured():
    """{elevation: {azimuth: (2, TAPS) array}} for the half sphere on the right."""
    rings = {}
    with zipfile.ZipFile(HERE / "kemar" / "compact.zip") as archive:
        for name in archive.namelist():
            if not name.endswith(".wav"):
                continue
            elevation, azimuth = name.split("/")[-1][1:-5].split("e")
            with wave.open(io.BytesIO(archive.read(name))) as clip:
                raw = np.frombuffer(clip.readframes(TAPS), "<i2")
            ears = raw.reshape(TAPS, 2).T / 32768.0
            rings.setdefault(int(elevation), {})[int(azimuth)] = ears
    return dict(sorted(rings.items()))


def diffuse_field(rings):
    """The equalising gain per FFT bin: the inverse of the average over the sphere."""
    power, total = 0.0, 0.0
    for elevation, ring in rings.items():
        low, high = max(elevation - 5, -40), min(elevation + 5, 90)
        band = np.sin(np.radians(high)) - np.sin(np.radians(low))
        for azimuth, ears in ring.items():
            # A direction off the median plane stands for its mirror too.
            share = 1.0 if azimuth in (0, 180) else 2.0
            weight = band * share / sum(1.0 if a in (0, 180) else 2.0 for a in ring)
            both = np.abs(np.fft.rfft(ears, N)) ** 2
            power = power + weight * both.mean(axis=0)
            total += weight
    power = power / total
    hz = np.fft.rfftfreq(N, 1.0 / RATE)
    # A third of an octave of smoothing: the notches of single directions stay.
    smooth = np.array(
        [power[(hz >= f / 2 ** (1 / 6)) & (hz <= f * 2 ** (1 / 6))].mean() if f else power[0]
         for f in hz]
    )
    gain = 1.0 / np.sqrt(smooth)
    low, high = (np.searchsorted(hz, f) for f in EQ_BAND)
    gain[:low], gain[high:] = gain[low], gain[high]
    limit = 10.0 ** (EQ_LIMIT_DB / 20.0)
    return np.clip(gain, 1.0 / limit, limit)


def minimum_phase(magnitude):
    cepstrum = np.fft.irfft(np.log(np.maximum(magnitude, 1e-5)), N)
    cepstrum[1 : N // 2] *= 2.0
    cepstrum[N // 2 + 1 :] = 0.0
    return np.fft.irfft(np.exp(np.fft.rfft(cepstrum)), N)[:TAPS]


def extend_bass(magnitudes):
    """Both ears' magnitudes with the low end at the near ear's level."""
    hz = np.fft.rfftfreq(N, 1.0 / RATE)
    logs = np.log(np.maximum(magnitudes, 1e-5))
    band = (hz >= BASS_LEVEL[0]) & (hz <= BASS_LEVEL[1])
    level = logs[:, band].mean(axis=1).max()
    low, high = BASS_BLEND
    own = 0.5 - 0.5 * np.cos(np.pi * np.clip((hz - low) / (high - low), 0.0, 1.0))
    return np.exp(level + own * (logs - level))


def delay(response, filtered):
    """Samples `response` lags its minimum-phase form, by cross-correlation."""
    cross = np.fft.rfft(response, N) * np.conj(np.fft.rfft(filtered, N))
    # Below 3 kHz, where the head's shadow leaves the far ear a clean arrival.
    cross[np.fft.rfftfreq(N, 1.0 / RATE) > 3000.0] = 0.0
    lags = np.fft.irfft(cross, N * UP)[: TAPS * UP // 2]
    return float(np.argmax(lags)) / UP


def response(ears, gain):
    """One direction as `[delays, filters]`."""
    magnitudes = np.abs(np.fft.rfft(ears, N)) * gain
    # The arrival is timed on the measured band, so the bass does not move it.
    delays = [delay(ear, minimum_phase(m)) for ear, m in zip(ears, magnitudes)]
    filters = [minimum_phase(m) for m in extend_bass(magnitudes)]
    return [np.array(delays), np.array(filters)]


def mirrored(ring):
    """The whole circle from its right half: (azimuth, response, swapped)."""
    right = [(a, i, 0) for a, i in ring]
    left = [(360 - a, i, 1) for a, i in ring if a not in (0, 180)]
    return sorted(right + left)


def main():
    half = measured()
    gain = diffuse_field(half)
    responses, rings = [], []
    for elevation, ring in half.items():
        entries = []
        for azimuth, ears in sorted(ring.items()):
            entries.append((azimuth, len(responses)))
            responses.append(response(ears, gain))
        rings.append((elevation, mirrored(entries)))
    # Nothing was measured under -40: straight below is the lowest ring's average.
    lowest = rings[0][1]
    spectra = [np.abs(np.fft.rfft(responses[i][1][ear ^ s], N)) for _, i, s in lowest for ear in (0, 1)]
    average = np.exp(np.mean(np.log(np.maximum(spectra, 1e-5)), axis=0))
    below = minimum_phase(extend_bass(average[None])[0])
    late = np.mean([responses[i][0] for _, i, _ in lowest])
    responses.append([np.array([late, late]), np.array([below, below])])
    rings.insert(0, (-90, [(a, len(responses) - 1, 0) for a, _, _ in lowest]))
    # A pole ring has one direction: every azimuth of its neighbour reads it.
    top = rings[-1][1][0]
    rings[-1] = (90, [(a, top[1], 0) for a, _, _ in rings[-2][1]])

    first = min(r[0].min() for r in responses)
    scale = max(np.abs(r[1]).max() for r in responses) / 32767.0
    out = bytearray(struct.pack("<IIIIf", TAPS, RATE, len(responses), len(rings), scale))
    for delays, filters in responses:
        out += struct.pack("<ff", *(delays - first))
        out += np.round(filters / scale).astype("<i2").tobytes()
    for elevation, entries in rings:
        out += struct.pack("<fI", elevation, len(entries))
        for entry in entries:
            out += struct.pack("<HHH", *entry)
    (HERE / "kemar.bin").write_bytes(out)
    spread = max(r[0].max() for r in responses) - first
    print(f"{len(responses)} responses, {len(rings)} rings, {len(out)} bytes, "
          f"delays up to {spread:.1f} samples")
    for azimuth, i, _ in rings[5][1]:
        if azimuth <= 180 and azimuth % 15 == 0:
            print(azimuth, np.round(responses[i][0] - first, 1))


if __name__ == "__main__":
    main()
