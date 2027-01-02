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

// Encode the detected notes as a conventional single-track MIDI file.
// Basic Pitch gives times in seconds; 480 PPQ at 120 BPM is 960 ticks/second.
function notesToMidi(notes) {
  const ticksPerSecond = 960;
  const events = [
    { tick: 0, order: 0, bytes: [0xff, 0x51, 0x03, 0x07, 0xa1, 0x20] },
    { tick: 0, order: 1, bytes: [0xc0, 0x00] },
  ];
  for (const note of notes) {
    const start = Math.max(0, Math.round(note.startTimeSeconds * ticksPerSecond));
    const duration = Math.max(30, Math.round(note.durationSeconds * ticksPerSecond));
    const pitch = Math.max(0, Math.min(127, Math.round(note.pitchMidi)));
    const amplitude = Number.isFinite(note.amplitude) ? note.amplitude : 0.7;
    const velocity = Math.max(35, Math.min(127, Math.round(45 + amplitude * 95)));
    events.push({ tick: start, order: 2, bytes: [0x90, pitch, velocity] });
    events.push({ tick: start + duration, order: 0, bytes: [0x80, pitch, 0] });
  }
  const lastTick = events.reduce((highest, event) => Math.max(highest, event.tick), 0);
  events.push({ tick: lastTick + 1, order: 3, bytes: [0xff, 0x2f, 0x00] });
  events.sort((left, right) => left.tick - right.tick || left.order - right.order);

  const track = [];
  let previousTick = 0;
  for (const event of events) {
    pushVarLength(track, event.tick - previousTick);
    previousTick = event.tick;
    track.push(...event.bytes);
  }

  const header = [0x4d, 0x54, 0x68, 0x64, 0, 0, 0, 6, 0, 0, 0, 1, 0x01, 0xe0];
  const length = track.length;
  return new Uint8Array([
    ...header,
    0x4d, 0x54, 0x72, 0x6b,
    (length >>> 24) & 0xff,
    (length >>> 16) & 0xff,
    (length >>> 8) & 0xff,
    length & 0xff,
    ...track,
  ]);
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
      module.outputToNotesPoly(frames, onsets, 0.25, 0.25, 5),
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
