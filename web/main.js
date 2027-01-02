const loading = document.getElementById("loading");
const touchOnly =
  window.matchMedia?.("(hover: none) and (pointer: coarse)").matches ?? false;

// gpui_web reads keyboard and IME input through a hidden input appended to
// body. On touch-only devices keep the on-screen keyboard from covering the
// application; desktop keyboard and IME behaviour is left unchanged.
function keepKeyboardClosed(node) {
  if (node.tagName !== "INPUT") return;
  if (touchOnly) {
    node.readOnly = true;
    node.setAttribute("inputmode", "none");
  }
}

function watchPlatformInput() {
  document.querySelectorAll("body > input").forEach(keepKeyboardClosed);
  new MutationObserver((records) => {
    for (const record of records) {
      record.addedNodes.forEach(keepKeyboardClosed);
    }
  }).observe(document.body, { childList: true });
}

// gpui_web trusts ResizeObserverEntry.devicePixelContentBoxSize. Some
// browsers report CSS pixels there instead of device pixels, which offsets
// pointer input from the painted content. Keep exact browser sizes when they
// agree with CSS × devicePixelRatio; otherwise derive the expected size.
function correctDevicePixelContentBoxSize() {
  const proto = window.ResizeObserverEntry?.prototype;
  const descriptor = proto && Object.getOwnPropertyDescriptor(proto, "devicePixelContentBoxSize");
  if (!descriptor?.get) return;
  Object.defineProperty(proto, "devicePixelContentBoxSize", {
    ...descriptor,
    get() {
      const sizes = descriptor.get.call(this);
      const device = sizes?.[0];
      const { width, height } = this.contentRect;
      const dpr = window.devicePixelRatio || 1;
      const expectedWidth = width * dpr;
      const expectedHeight = height * dpr;
      if (
        device &&
        Math.abs(device.inlineSize - expectedWidth) <= 1 &&
        Math.abs(device.blockSize - expectedHeight) <= 1
      ) {
        return sizes;
      }
      return [{ inlineSize: Math.round(expectedWidth), blockSize: Math.round(expectedHeight) }];
    },
  });
}

// Browser-side MIDI import bridge. Rust calls __goMidiChooseMidiFiles from the
// Import button; the hidden input gives us the browser-native file picker.
// Bytes are then handed to the WASM queue and parsed on the next UI poll.
function installMidiImportBridge(wasm) {
  globalThis.__goMidiChooseMidiFiles = () => {
    const input = document.createElement("input");
    input.type = "file";
    input.multiple = true;
    input.accept = ".mid,.midi,audio/midi,audio/x-midi";
    input.style.display = "none";
    let cleaned = false;
    const cleanup = () => {
      if (cleaned) return;
      cleaned = true;
      input.remove();
    };
    input.addEventListener("cancel", cleanup);
    input.addEventListener("change", async () => {
      const files = Array.from(input.files ?? []);
      cleanup();
      for (const file of files) {
        try {
          const bytes = new Uint8Array(await file.arrayBuffer());
          wasm.enqueueMidiImport(file.name, bytes);
        } catch (error) {
          console.error("GO_MIDI! Web failed to read MIDI file:", file.name, error);
        }
      }
    });
    document.body.appendChild(input);
    input.click();
  };
}

// A small WebAudio suffix for the shared audition mode. Each MIDI note feeds a
// short envelope on a browser oscillator; desktop still uses Windows MIDI.
let audioContext = null;
let audioMaster = null;
let audioUnavailable = false;
const activeVoices = new Map();

function getAudioContext() {
  if (audioContext || audioUnavailable) return audioContext;
  const AudioContextClass = window.AudioContext ?? window.webkitAudioContext;
  if (!AudioContextClass) {
    audioUnavailable = true;
    return null;
  }
  try {
    audioContext = new AudioContextClass();
    audioMaster = audioContext.createGain();
    audioMaster.gain.value = 0.35;
    audioMaster.connect(audioContext.destination);
  } catch (error) {
    audioUnavailable = true;
    audioContext = null;
    console.warn("GO_MIDI! WebAudio unavailable:", error);
  }
  return audioContext;
}

function unlockAudio() {
  const context = getAudioContext();
  if (context?.state === "suspended") {
    context.resume().catch(() => {});
  }
}

function installAudioBridge() {
  globalThis.__goMidiAudioEvent = (isOn, pitch, channel, velocity, program) => {
    const context = getAudioContext();
    if (!context || !audioMaster) return;
    const key = `${channel}:${pitch}`;
    if (!isOn) {
      const voices = activeVoices.get(key);
      const voice = voices?.shift();
      if (!voice) return;
      if (voices.length === 0) activeVoices.delete(key);
      const now = context.currentTime;
      voice.gain.gain.cancelScheduledValues(now);
      voice.gain.gain.setTargetAtTime(0.0001, now, 0.07);
      setTimeout(() => {
        try {
          voice.osc.stop();
        } catch {}
        voice.gain.disconnect();
      }, 450);
      return;
    }

    const now = context.currentTime;
    const osc = context.createOscillator();
    const gain = context.createGain();
    const peak = Math.max(0.02, Math.min(0.22, (velocity / 127) * 0.16));
    osc.type = program >= 32 && program < 40 ? "sawtooth" : "triangle";
    osc.frequency.value = 440 * 2 ** ((pitch - 69) / 12);
    gain.gain.setValueAtTime(0.0001, now);
    gain.gain.exponentialRampToValueAtTime(peak, now + 0.012);
    osc.connect(gain);
    gain.connect(audioMaster);
    osc.start(now);
    const voices = activeVoices.get(key) ?? [];
    voices.push({ osc, gain });
    activeVoices.set(key, voices);
  };
  globalThis.__goMidiAudioReset = () => {
    for (const voices of activeVoices.values()) {
      for (const voice of voices) {
        try {
          voice.osc.stop();
        } catch {}
        voice.gain.disconnect();
      }
    }
    activeVoices.clear();
  };
  window.addEventListener("pointerdown", unlockAudio, { capture: true });
  window.addEventListener("keydown", unlockAudio, { capture: true });
}

function aiMidiNameFromFile(name) {
  const base = (name.replace(/\.[^.]+$/, "") || "AI 歌曲")
    .replace(/[\\/:*?"<>|]/g, "_")
    .trim()
    .slice(0, 60);
  return `${base || "AI 歌曲"} (AI).mid`;
}

function installAiBridge(wasm) {
  let aiBusy = false;
  let aiWorker = null;
  let aiSelectedFile = null;
  const fail = (message) => {
    aiBusy = false;
    wasm.aiTranscriptionFailed(String(message ?? "AI 识别失败"));
  };

  async function transcribe(file) {
    aiBusy = true;
    wasm.aiTranscriptionStarted(file.name);
    wasm.aiTranscriptionProgress(0, "正在读取音频…");
    try {
      const encoded = await file.arrayBuffer();
      if (encoded.byteLength === 0) throw new Error("音频文件为空");
      const AudioContextClass = window.AudioContext ?? window.webkitAudioContext;
      if (!AudioContextClass) throw new Error("当前浏览器不支持音频解码");
      const decodeContext = new AudioContextClass({ sampleRate: 22050 });
      let decoded;
      try {
        decoded = await decodeContext.decodeAudioData(encoded);
      } finally {
        await decodeContext.close?.();
      }
      if (decoded.duration > 600) {
        throw new Error("音频超过 10 分钟，暂不适合在浏览器内转换");
      }
      let samples;
      if (decoded.sampleRate === 22050) {
        samples = new Float32Array(decoded.length);
        for (let channel = 0; channel < decoded.numberOfChannels; channel++) {
          const data = decoded.getChannelData(channel);
          for (let i = 0; i < decoded.length; i++) {
            samples[i] += data[i] / decoded.numberOfChannels;
          }
        }
      } else {
        const offline = new OfflineAudioContext(
          1,
          Math.max(1, Math.ceil(decoded.duration * 22050)),
          22050,
        );
        const source = offline.createBufferSource();
        source.buffer = decoded;
        source.connect(offline.destination);
        source.start();
        samples = (await offline.startRendering()).getChannelData(0).slice();
      }
      wasm.aiTranscriptionProgress(0.04, "正在加载 AI 识别模型…");
      aiWorker = new Worker(new URL("./ai-transcribe-worker.js", import.meta.url), {
        type: "module",
      });
      aiWorker.onmessage = (event) => {
        const message = event.data ?? {};
        if (message.type === "progress") {
          wasm.aiTranscriptionProgress(
            Number(message.value) || 0,
            String(message.stage || "正在识别音符…"),
          );
        } else if (message.type === "done") {
          aiBusy = false;
          aiWorker?.terminate();
          aiWorker = null;
          aiSelectedFile = null;
          wasm.aiTranscriptionFinished(message.midiName, message.midiBytes);
        } else if (message.type === "error") {
          aiWorker?.terminate();
          aiWorker = null;
          fail(message.message || "AI 识别失败");
        }
      };
      aiWorker.onerror = (event) => {
        aiWorker?.terminate();
        aiWorker = null;
        fail(event.message || "AI 识别线程发生错误");
      };
      aiWorker.postMessage(
        { type: "transcribe", samples, midiName: aiMidiNameFromFile(file.name) },
        [samples.buffer],
      );
    } catch (error) {
      fail(error?.message ?? error);
    }
  }

  globalThis.__goMidiChooseAiSong = () => {
    if (aiBusy) return;
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".mp3,.wav,.ogg,.flac,.m4a,.aac,audio/*";
    input.style.display = "none";
    let cleaned = false;
    const cleanup = () => {
      if (cleaned) return;
      cleaned = true;
      input.remove();
    };
    input.addEventListener("cancel", cleanup);
    input.addEventListener("change", () => {
      const file = input.files?.[0];
      cleanup();
      if (file) {
        aiSelectedFile = file;
        wasm.aiTranscriptionSelected(file.name);
      }
    });
    document.body.appendChild(input);
    input.click();
  };

  globalThis.__goMidiStartAiTranscription = () => {
    if (aiBusy || !aiSelectedFile) return;
    void transcribe(aiSelectedFile);
  };
}

function showError(error) {
  console.error("GO_MIDI! Web failed to initialize:", error);
  if (!loading) return;
  loading.innerHTML = "";
  const card = document.createElement("div");
  card.className = "loading-card error";
  const spinner = document.createElement("div");
  spinner.className = "spinner";
  const title = document.createElement("h1");
  title.textContent = "GO_MIDI! Web 启动失败";
  const message = document.createElement("p");
  message.className = "detail";
  message.textContent = String(error?.message ?? error);
  const hint = document.createElement("p");
  hint.className = "hint";
  hint.textContent =
    "请通过 HTTP 静态服务器打开本页面，并确认浏览器支持 WebGPU 或 WebGL2。控制台中可查看完整错误。";
  card.append(spinner, title, message, hint);
  loading.append(card);
}

async function start() {
  watchPlatformInput();
  correctDevicePixelContentBoxSize();

  if (window.location.protocol === "file:") {
    throw new Error("不能直接以 file:// 打开 Web 版，请启动本地 HTTP 服务器后访问。");
  }

  installAudioBridge();
  const wasm = await import("./go_midi_rust.js");
  await wasm.default();
  installMidiImportBridge(wasm);
  installAiBridge(wasm);
  wasm.run();
  loading?.remove();
}

start().catch(showError);
