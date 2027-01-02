// Audio-to-MIDI inference runs in a module worker so decoding/progress stays
// responsive. Basic Pitch and TensorFlow.js are loaded from jsDelivr on first
// use; uploaded audio is decoded and analysed only inside this browser.

const BASIC_PITCH_MODULE =
  "https://cdn.jsdelivr.net/npm/@spotify/basic-pitch@1.0.1/+esm";
const BASIC_PITCH_MODEL =
  "https://cdn.jsdelivr.net/npm/@spotify/basic-pitch@1.0.1/model/model.json";

let enginePromise = null;

function loadEngine() {
  if (!enginePromise) {
    enginePromise = (async () => {
      const module = await import(BASIC_PITCH_MODULE);
      const engine = new module.BasicPitch(BASIC_PITCH_MODEL);
      await engine.model;
      return { module, engine };
    })();
  }
  return enginePromise;
}

function pushVarLength(bytes, value) {
  let current = Math.max(0, Math.floor(value));
  const buffer = [current & 0x7f];
  while ((current >>= 7) > 0) {
    buffer.unshift((current & 0x7f) | 0x80);
  }
  bytes.push(...buffer);
}

// A lightweight skyline heuristic: the highest note that is actually sounding
// becomes the lead line; simultaneous lower notes stay in the accompaniment.
// This is not source separation, but keeps a full mix playable as two parts.
function splitMelodyAndAccompaniment(notes) {
  const ordered = [...notes].sort(
    (left, right) =>
      left.startTimeSeconds - right.startTimeSeconds ||
      right.pitchMidi - left.pitchMidi ||
      right.durationSeconds - left.durationSeconds,
  );
  const melody = [];
  const accompaniment = [];
  let melodyEnd = -Infinity;
  let melodyPitch = 0;
  for (const note of ordered) {
    const overlaps = note.startTimeSeconds < melodyEnd - 0.06;
    const higher = melody.length > 0 && note.pitchMidi > melodyPitch + 1;
    if (melody.length === 0 || !overlaps || higher) {
      melody.push(note);
      melodyEnd = note.startTimeSeconds + note.durationSeconds;
      melodyPitch = note.pitchMidi;
    } else {
      accompaniment.push(note);
    }
  }
  return { melody, accompaniment };
}

function encodeMidiTrack(name, channel, notes, includeTempo) {
  const ticksPerSecond = 960;
  const events = [];
  if (includeTempo) {
    events.push({ tick: 0, order: 0, bytes: [0xff, 0x51, 0x03, 0x07, 0xa1, 0x20] });
  }
  const nameBytes = Array.from(new TextEncoder().encode(name));
  const nameEvent = [0xff, 0x03];
  pushVarLength(nameEvent, nameBytes.length);
  nameEvent.push(...nameBytes);
  events.push({ tick: 0, order: 1, bytes: nameEvent });
  events.push({ tick: 0, order: 2, bytes: [0xc0 | channel, 0x00] });
  for (const note of notes) {
    const start = Math.max(0, Math.round(note.startTimeSeconds * ticksPerSecond));
    const duration = Math.max(30, Math.round(note.durationSeconds * ticksPerSecond));
    const pitch = Math.max(0, Math.min(127, Math.round(note.pitchMidi)));
    const amplitude = Number.isFinite(note.amplitude) ? note.amplitude : 0.7;
    const velocity = Math.max(35, Math.min(127, Math.round(45 + amplitude * 95)));
    events.push({ tick: start, order: 4, bytes: [0x90 | channel, pitch, velocity] });
    events.push({ tick: start + duration, order: 3, bytes: [0x80 | channel, pitch, 0] });
  }
  const lastTick = events.reduce((highest, event) => Math.max(highest, event.tick), 0);
  events.push({ tick: lastTick + 1, order: 5, bytes: [0xff, 0x2f, 0x00] });
  events.sort((left, right) => left.tick - right.tick || left.order - right.order);

  const track = [];
  let previousTick = 0;
  for (const event of events) {
    pushVarLength(track, event.tick - previousTick);
    previousTick = event.tick;
    track.push(...event.bytes);
  }
  return track;
}

// Basic Pitch gives times in seconds; 480 PPQ at 120 BPM is 960 ticks/second.
// Emit exactly two instrument tracks (Melody + Accompaniment), with tempo in
// the Melody track so the app's track count matches the two audible parts.
function notesToMidi(notes) {
  const { melody, accompaniment } = splitMelodyAndAccompaniment(notes);
  const tracks = [
    encodeMidiTrack("Melody", 0, melody, true),
    encodeMidiTrack("Accompaniment", 1, accompaniment, false),
  ];
  // Format 1, two tracks, 480 ticks per quarter note.
  const bytes = [0x4d, 0x54, 0x68, 0x64, 0, 0, 0, 6, 0, 1, 0, 2, 0x01, 0xe0];
  for (const track of tracks) {
    const length = track.length;
    bytes.push(
      0x4d,
      0x54,
      0x72,
      0x6b,
      (length >>> 24) & 0xff,
      (length >>> 16) & 0xff,
      (length >>> 8) & 0xff,
      length & 0xff,
      ...track,
    );
  }
  return new Uint8Array(bytes);
}

self.onmessage = async (event) => {
  if (event.data?.type !== "transcribe") return;
  const { samples, midiName } = event.data;
  try {
    postMessage({ type: "progress", value: 0.06, stage: "正在加载 AI 识别模型…" });
    const { module, engine } = await loadEngine();
    postMessage({ type: "progress", value: 0.08, stage: "正在识别音符…" });
    const frames = [];
    const onsets = [];
    let lastPercent = -1;
    await engine.evaluateModel(
      samples,
      (batchFrames, batchOnsets, _contours) => {
        for (const frame of batchFrames) frames.push(frame);
        for (const onset of batchOnsets) onsets.push(onset);
      },
      (percent) => {
        if (percent - lastPercent >= 0.01 || percent >= 1) {
          lastPercent = percent;
          postMessage({
            type: "progress",
            value: 0.08 + percent * 0.92,
            stage: "正在识别音符…",
          });
        }
      },
    );
    const rawNotes = module.noteFramesToTime(
      module.outputToNotesPoly(frames, onsets, 0.5, 0.3, 5),
    );
    const notes = rawNotes
      .filter(
        (note) =>
          Number.isFinite(note.startTimeSeconds) &&
          note.startTimeSeconds >= 0 &&
          Number.isFinite(note.durationSeconds) &&
          note.durationSeconds > 0 &&
          Number.isFinite(note.pitchMidi),
      )
      .sort(
        (left, right) =>
          left.startTimeSeconds - right.startTimeSeconds || left.pitchMidi - right.pitchMidi,
      );
    if (notes.length === 0) {
      postMessage({
        type: "error",
        message: "没有识别到音符，请尝试旋律或节奏更清晰的音频。",
      });
      return;
    }
    const midiBytes = notesToMidi(notes);
    postMessage({ type: "done", midiName, midiBytes }, [midiBytes.buffer]);
  } catch (error) {
    postMessage({
      type: "error",
      message: `无法加载识别模型或分析音频：${error?.message ?? error}`,
    });
  }
};
