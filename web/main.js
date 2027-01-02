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
  const backendUrl = String(
    globalThis.__GO_MIDI_MUSCRIPTOR_URL || "http://127.0.0.1:8222",
  ).replace(/\/+$/, "");
  const clientId =
    globalThis.crypto?.randomUUID?.() ??
    `go-midi-web-${Date.now()}-${Math.random().toString(16).slice(2)}`;
  let aiBusy = false;
  let aiAbort = null;
  let aiSelectedFile = null;
  let aiRun = 0;
  const fail = (message) => {
    aiBusy = false;
    wasm.aiTranscriptionFailed(String(message ?? "AI 识别失败"));
  };

  const decodeBase64 = (text) => {
    const binary = atob(text);
    const bytes = new Uint8Array(binary.length);
    for (let index = 0; index < binary.length; index++) {
      bytes[index] = binary.charCodeAt(index);
    }
    return bytes;
  };

  async function transcribe(file) {
    const run = ++aiRun;
    aiBusy = true;
    wasm.aiTranscriptionStarted(file.name);
    wasm.aiTranscriptionProgress(0, "正在上传音频到本机 MuScriptor 后台…");
    const controller = new AbortController();
    aiAbort = controller;
    try {
      const form = new FormData();
      form.append("file", file, file.name);
      form.append("detect_tempo", "best-effort");
      let response;
      try {
        response = await fetch(`${backendUrl}/transcribe`, {
          method: "POST",
          body: form,
          signal: controller.signal,
          headers: { "X-Client-Id": clientId },
        });
      } catch (error) {
        if (run !== aiRun) return;
        throw new Error(
          `无法连接本机 MuScriptor 后台（${backendUrl}）。请先运行 scripts\\start-muscriptor.ps1，并确认模型已加载。`,
        );
      }
      if (run !== aiRun) return;
      if (!response.ok) {
        const body = await response.text().catch(() => "");
        let detail = "";
        try {
          const parsed = JSON.parse(body);
          if (typeof parsed.detail === "string") detail = parsed.detail;
        } catch {
          // Non-JSON proxy errors are reported below with their HTTP status.
        }
        if (response.status === 413) {
          throw new Error("音频超过 MuScriptor 后台 15 分钟的处理上限。");
        }
        if (response.status === 503) {
          throw new Error(
            detail
              ? `MuScriptor 后台忙碌：${detail}`
              : "MuScriptor 后台正在处理另一首歌曲，请稍后重试。",
          );
        }
        throw new Error(
          `MuScriptor 后台返回 HTTP ${response.status}${detail ? `：${detail}` : ""}`,
        );
      }
      if (!response.body) {
        throw new Error("MuScriptor 后台未返回可读取的事件流。");
      }
      wasm.aiTranscriptionProgress(0.04, "MuScriptor 正在识别音符与乐器…");
      const reader = response.body.getReader();
      const decoder = new TextDecoder();
      let buffer = "";
      while (true) {
        const { done, value } = await reader.read();
        if (run !== aiRun) return;
        if (done) break;
        buffer += decoder.decode(value, { stream: true });
        let boundary;
        while ((boundary = buffer.indexOf("\n\n")) >= 0) {
          const block = buffer.slice(0, boundary);
          buffer = buffer.slice(boundary + 2);
          for (const line of block.split("\n")) {
            const trimmed = line.trimStart();
            if (!trimmed.startsWith("data:")) continue;
            const payload = trimmed.slice(5).trim();
            if (!payload) continue;
            let message;
            try {
              message = JSON.parse(payload);
            } catch {
              continue;
            }
            if (message.type === "progress") {
              const total = Math.max(1, Number(message.total) || 1);
              const completed = Math.max(0, Number(message.completed) || 0);
              if (completed >= total) {
                wasm.aiTranscriptionProgress(0.92, "正在检测节拍并整理 MIDI…");
              } else {
                wasm.aiTranscriptionProgress(
                  Math.min(0.9, 0.04 + (0.86 * completed) / total),
                  "MuScriptor 正在识别音符与乐器…",
                );
              }
            } else if (message.type === "transcription_complete") {
              if (typeof message.data !== "string") {
                throw new Error("MuScriptor 没有返回 MIDI 数据。");
              }
              const bytes = decodeBase64(message.data);
              aiBusy = false;
              aiAbort = null;
              wasm.aiTranscriptionFinished(aiMidiNameFromFile(file.name), bytes);
              return;
            }
          }
        }
      }
      if (run !== aiRun) return;
      throw new Error("MuScriptor 后台在返回 MIDI 前中断了响应。");
    } catch (error) {
      if (run !== aiRun) return;
      if (aiAbort === controller) aiAbort = null;
      fail(error?.message ?? error);
    }
  }

  globalThis.__goMidiChooseAiSong = () => {
    if (aiBusy) return;
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".mp3,.wav,.ogg,.flac,.m4a,.aac,.aiff,.aif,.caf,audio/*";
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

  globalThis.__goMidiCancelAiTranscription = () => {
    aiRun += 1;
    aiAbort?.abort();
    aiAbort = null;
    aiBusy = false;
    aiSelectedFile = null;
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
