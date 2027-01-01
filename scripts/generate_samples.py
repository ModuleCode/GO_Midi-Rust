"""Generate original, royalty-free demo MIDI files for GO_MIDI! Rust.

Run from the project root:
    python scripts/generate_samples.py
"""
from __future__ import annotations

import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SAMPLES = ROOT / "samples"


def vlq(value: int) -> bytes:
    value = int(value)
    out = [value & 0x7F]
    value >>= 7
    while value:
        out.append((value & 0x7F) | 0x80)
        value >>= 7
    return bytes(reversed(out))


def meta(kind: int, payload: bytes) -> bytes:
    return bytes([0xFF, kind]) + vlq(len(payload)) + payload


def track_chunk(events: list[tuple[int, int, bytes]]) -> bytes:
    events = sorted(events, key=lambda event: (event[0], event[1]))
    body = bytearray()
    last = 0
    for tick, _, data in events:
        body += vlq(tick - last)
        body += data
        last = tick
    body += b"\x00\xFF\x2F\x00"
    return b"MTrk" + struct.pack(">I", len(body)) + bytes(body)


def midi_file(tracks: list[bytes], fmt: int = 1, division: int = 480) -> bytes:
    return b"MThd" + struct.pack(">IHHH", 6, fmt, len(tracks), division) + b"".join(tracks)


def note(tick: int, length: int, pitch: int, velocity: int = 88, channel: int = 0) -> list[tuple[int, int, bytes]]:
    return [
        (tick, 2, bytes([0x90 | channel, pitch, velocity])),
        (tick + length, 1, bytes([0x80 | channel, pitch, 0])),
    ]


def tempo_track(name: str, bpm: float, changes: list[tuple[int, float]] | None = None,
                beats: int = 4, beat_type: int = 4) -> bytes:
    tempo = int(round(60_000_000 / bpm))
    events = [
        (0, 0, meta(0x03, name.encode("utf-8"))),
        (0, 0, meta(0x51, tempo.to_bytes(3, "big"))),
        (0, 0, meta(0x58, bytes([beats, {1: 0, 2: 1, 4: 2, 8: 3, 16: 4}[beat_type], 24, 8]))),
    ]
    for tick, new_bpm in changes or []:
        events.append((tick, 0, meta(0x51, int(round(60_000_000 / new_bpm)).to_bytes(3, "big"))))
    return track_chunk(events)


def program_change(tick: int, program: int, channel: int = 0) -> tuple[int, int, bytes]:
    return (tick, 0, bytes([0xC0 | channel, program]))


def make_galaxy_etude() -> bytes:
    """8 bars / 32 beats, 96→104 BPM, melody + chords + bass + percussion."""
    division = 480
    beat = division
    tracks: list[bytes] = []

    # Track 0: tempo map. 96 BPM for bars 1–4, then 104 BPM for bars 5–8.
    tracks.append(
        tempo_track(
            "星河练习曲 · 速度与拍号",
            96,
            changes=[(16 * beat, 104)],
        )
    )

    # Track 1: flowing eighth-note melody (original, C major → A minor colour).
    melody_bars = [
        [76, 79, 84, 79, 76, 79, 84, 79],  # C
        [81, 84, 88, 84, 81, 84, 88, 86],  # Am
        [77, 81, 84, 81, 77, 81, 84, 88],  # F
        [79, 83, 86, 83, 79, 83, 86, 91],  # G
        [84, 88, 91, 88, 84, 88, 91, 88],  # C (higher voicing, tempo lifts)
        [81, 84, 88, 84, 81, 84, 88, 86],  # Am
        [77, 81, 84, 89, 88, 84, 81, 77],  # F → G colour
        [79, 83, 86, 91, 88, 86, 83, 79],  # G → resolution
    ]
    melody_events = [
        (0, 0, meta(0x03, "主旋律 · 星屑钢琴".encode("utf-8"))),
        program_change(0, 0, 0),
    ]
    for bar_index, bar in enumerate(melody_bars):
        bar_tick = bar_index * 4 * beat
        for step, pitch in enumerate(bar):
            tick = bar_tick + step * (beat // 2)
            velocity = 96 if step in (0, 4) else 82
            melody_events.extend(note(tick, beat // 2 - 12, pitch, velocity, 0))
    tracks.append(track_chunk(melody_events))

    # Track 2: sustained triads — these become staggered arpeggios in 和弦分解 mode.
    chords = [
        (48, 52, 55),  # C3 E3 G3 → played from C3 voicing
        (45, 48, 52),  # A2 C3 E3
        (41, 45, 48),  # F2 A2 C3
        (43, 47, 50),  # G2 B2 D3
        (48, 52, 55),
        (45, 48, 52),
        (41, 45, 48),
        (43, 47, 50),
    ]
    harmony_events = [
        (0, 0, meta(0x03, "和声 · 弦乐铺底".encode("utf-8"))),
        program_change(0, 48, 1),
    ]
    for bar_index, chord in enumerate(chords):
        tick = bar_index * 4 * beat
        for pitch in chord:
            harmony_events.extend(note(tick, 4 * beat - 40, pitch + 12, 58, 1))
    tracks.append(track_chunk(harmony_events))

    # Track 3: bass line (GM program 33 → excluded from global smart-transpose histogram).
    roots = [36, 33, 29, 31, 36, 33, 29, 31]
    bass_events = [(0, 0, meta(0x03, "低音 · Finger Bass".encode("utf-8"))), program_change(0, 33, 2)]
    for bar_index, root in enumerate(roots):
        tick = bar_index * 4 * beat
        bass_events.extend(note(tick, beat - 20, root, 86, 2))
        bass_events.extend(note(tick + beat, beat - 20, root + 7, 72, 2))
        bass_events.extend(note(tick + 2 * beat, beat - 20, root + 12, 76, 2))
        bass_events.extend(note(tick + 3 * beat, beat - 20, root + 7, 70, 2))
    tracks.append(track_chunk(bass_events))

    # Track 4: percussion on channel 10 (zero-based 9); skipped by "all tracks" playback.
    drums = [
        (36, 100), (42, 62), (38, 90), (42, 62),
        (36, 94), (42, 64), (38, 90), (42, 68),
    ]
    drum_events = [(0, 0, meta(0x03, "节拍 · 打击乐".encode("utf-8")))]
    for bar_index in range(len(chords)):
        base = bar_index * 4 * beat
        for step, (pitch, velocity) in enumerate(drums):
            drum_events.extend(note(base + step * (beat // 2), 50, pitch, velocity, 9))
    tracks.append(track_chunk(drum_events))

    return midi_file(tracks, fmt=1, division=division)


def make_morning_improvisation() -> bytes:
    """Format 0, single track, 112 BPM, 12 bars, includes a tempo change and light syncopation."""
    beat = 480
    events = [
        (0, 0, meta(0x03, "晨光即兴曲".encode("utf-8"))),
        (0, 0, meta(0x51, int(round(60_000_000 / 112)).to_bytes(3, "big"))),
        (0, 0, meta(0x58, bytes([4, 2, 24, 8]))),
        program_change(0, 4, 0),
    ]
    progression = [
        [60, 64, 67, 72, 67, 64, 62, 64],
        [57, 60, 64, 69, 64, 60, 59, 57],
        [53, 57, 60, 65, 60, 57, 55, 57],
        [55, 59, 62, 67, 62, 59, 60, 62],
    ]
    for bar_index in range(12):
        phrase = progression[bar_index % len(progression)]
        base = bar_index * 4 * beat
        for step, pitch in enumerate(phrase):
            tick = base + step * (beat // 2) + (24 if bar_index >= 4 and step in (2, 6) else 0)
            velocity = 86 if step == 0 else 74
            events.extend(note(tick, beat // 2 - 16, pitch, velocity, 0))
        if bar_index in (3, 7, 11):
            # a soft whole-note pad underneath
            for pitch in (48, 55):
                events.extend(note(base, 4 * beat - 20, pitch, 52, 0))
        if bar_index == 6:
            events.append((base, 0, meta(0x51, int(round(60_000_000 / 120)).to_bytes(3, "big"))))
    return midi_file([track_chunk(events)], fmt=0, division=beat)


def main() -> None:
    SAMPLES.mkdir(parents=True, exist_ok=True)
    (SAMPLES / "星河练习曲.mid").write_bytes(make_galaxy_etude())
    (SAMPLES / "晨光即兴曲.mid").write_bytes(make_morning_improvisation())
    for path in sorted(SAMPLES.glob("*.mid")):
        print(f"{path.name}: {path.stat().st_size} bytes")


if __name__ == "__main__":
    main()
