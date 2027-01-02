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

  const wasm = await import("./go_midi_rust.js");
  await wasm.default();
  wasm.run();
  loading?.remove();
}

start().catch(showError);
