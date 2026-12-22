// Runs a plugin in the page: its window here, its sound in the audio thread (public/demo/worklet.js).
// The functions called on `x` are the ones that src/web.rs of the plugin exports.

const KEYS = "awsedftgyhujkolp";

class Demo {
  private canvas: HTMLCanvasElement;
  private pen: CanvasRenderingContext2D;
  private button: HTMLButtonElement;
  private status: HTMLElement;
  private chips: HTMLButtonElement[];
  private x!: any;
  private w = 0;
  private bytes!: ArrayBuffer;
  private audio?: AudioContext;
  private node?: AudioWorkletNode;
  private sent = new Float32Array(0);
  private preset = -2;
  private playing = false;
  private visible = false;
  private stale = true;
  private slow = false;
  private skip = false;
  private loading?: Promise<void>;
  private held = new Map<string, number>();
  private octave = 48;

  constructor(private root: HTMLElement) {
    this.canvas = root.querySelector("canvas")!;
    this.pen = this.canvas.getContext("2d", { alpha: false })!;
    this.button = root.querySelector("[data-play]")!;
    this.status = root.querySelector("[data-status]")!;
    this.chips = [...root.querySelectorAll<HTMLButtonElement>("[data-preset]")];

    this.button.addEventListener("click", () => this.guard(() => this.toggle()));
    this.chips.forEach((chip, i) => chip.addEventListener("click", () => this.guard(() => this.choose(i))));
    this.mouse();
    this.keys();

    new IntersectionObserver(([e]) => {
      this.visible = e.isIntersecting;
      // Swaps the picture for the real window as soon as it is looked at.
      if (this.visible) this.guard(() => this.load());
    }).observe(this.canvas);
    new ResizeObserver(() => (this.stale = true)).observe(this.canvas);
    document.addEventListener("visibilitychange", () => {
      if (document.hidden) this.stop();
    });
  }

  private async guard(run: () => Promise<void> | void) {
    try {
      await run();
    } catch (e) {
      console.error(e);
      this.status.textContent = "The demo could not start in this browser. The pictures below show the same window.";
      this.button.disabled = true;
    }
  }

  private load() {
    this.loading ??= (async () => {
      const res = await fetch(this.root.dataset.wasm!);
      if (!res.ok) throw new Error(`${res.url}: ${res.status}`);
      this.bytes = await res.arrayBuffer();
      const { instance } = await WebAssembly.instantiate(this.bytes, {});
      this.x = instance.exports;
      this.w = this.x.window_new();
      this.root.classList.add("ready");
      requestAnimationFrame(() => this.frame());
    })();
    return this.loading;
  }

  /** Browsers only allow sound after a click, so the audio starts with the first one. */
  private async sound() {
    await this.load();
    if (!this.audio) {
      this.audio = new AudioContext({ latencyHint: "interactive" });
      await this.audio.audioWorklet.addModule(this.root.dataset.worklet!);
      this.sent = this.params();
      this.node = new AudioWorkletNode(this.audio, "ghostnote-plugin", {
        numberOfInputs: 0,
        outputChannelCount: [2],
        processorOptions: { bytes: this.bytes, params: [...this.sent] },
      });
      this.node.port.onmessage = ({ data }) => this.floats(this.x.window_view(this.w), data.length).set(data);
      this.node.onprocessorerror = () => this.guard(() => Promise.reject(new Error("the sound stopped")));
      this.node.connect(this.audio.destination);
    }
    if (this.audio.state !== "running") await this.audio.resume();
  }

  private floats(at: number, length: number) {
    return new Float32Array(this.x.memory.buffer, at, length);
  }

  private params() {
    const at = this.x.window_params(this.w);
    return this.floats(at, this.x.param_count()).slice();
  }

  private async toggle() {
    if (this.playing) return this.stop();
    await this.sound();
    this.playing = true;
    this.sendPhrase();
    this.show();
  }

  private stop() {
    if (!this.playing) return;
    this.playing = false;
    this.node?.port.postMessage({ stop: true });
    this.show();
  }

  private async choose(preset: number) {
    await this.sound();
    this.x.window_load(this.w, preset);
    this.sendParams();
    this.playing = true;
    this.sendPhrase();
    this.show();
  }

  private sendParams() {
    if (!this.node) return;
    const now = this.params();
    now.forEach((v, id) => {
      if (v !== this.sent[id]) this.node!.port.postMessage({ param: [id, v] });
    });
    this.sent = now;
  }

  private sendPhrase() {
    this.preset = this.x.window_preset(this.w);
    const at = this.x.window_phrase(this.w);
    const notes = this.floats(at, this.x.window_phrase_len(this.w)).slice();
    this.node?.port.postMessage({ phrase: { notes, length: this.x.phrase_seconds() } });
  }

  private show() {
    this.root.classList.toggle("playing", this.playing);
    this.button.setAttribute("aria-pressed", String(this.playing));
    this.button.querySelector("[data-label]")!.textContent = this.playing ? "Stop" : "Play";
    this.chips.forEach((c, i) => c.setAttribute("aria-pressed", String(i === this.preset)));
  }

  private frame() {
    requestAnimationFrame(() => this.frame());
    if (!this.visible) return;
    this.sendParams();
    const preset = this.x.window_preset(this.w);
    if (preset !== this.preset) {
      this.preset = preset;
      // Another preset in the window's own menu: play what suits it.
      if (this.playing && preset >= 0) this.sendPhrase();
      this.show();
    }
    for (let n; (n = this.x.window_note(this.w)) >= 0; ) {
      const [note, on] = [n & 255, n >= 256];
      this.guard(async () => {
        await this.sound();
        this.node!.port.postMessage({ note: [note, on ? 0.8 : 0] });
      });
    }
    // Slow computers draw every other frame.
    this.skip = this.slow && !this.skip;
    if (this.skip || (!this.x.window_tick(this.w) && !this.stale)) return;
    this.stale = false;
    const started = performance.now();
    const css = this.canvas.clientWidth;
    const scale = Math.min((css * devicePixelRatio) / this.x.window_width(), 2);
    const [w, h] = [this.x.window_width(), this.x.window_height()].map((v) => Math.round(v * scale));
    const at = this.x.window_render(this.w, scale);
    if (!at) return;
    if (this.canvas.width !== w || this.canvas.height !== h) Object.assign(this.canvas, { width: w, height: h });
    this.pen.putImageData(new ImageData(new Uint8ClampedArray(this.x.memory.buffer, at, w * h * 4), w, h), 0, 0);
    this.slow = performance.now() - started > 10;
  }

  private mouse() {
    const c = this.canvas;
    let last = { t: 0, x: 0, y: 0 };
    const at = (e: PointerEvent): [number, number] => {
      const box = c.getBoundingClientRect();
      const k = this.x.window_width() / box.width;
      return [(e.clientX - box.left) * k, (e.clientY - box.top) * k];
    };
    c.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || !this.x) return;
      c.setPointerCapture(e.pointerId);
      const [x, y] = at(e);
      const double = e.timeStamp - last.t < 400 && Math.hypot(x - last.x, y - last.y) < 6;
      last = { t: double ? 0 : e.timeStamp, x, y };
      this.x.window_down(this.w, x, y, double);
    });
    c.addEventListener("pointermove", (e) => this.x?.window_move(this.w, ...at(e), e.shiftKey));
    c.addEventListener("pointercancel", () => this.x?.window_up(this.w));
    c.addEventListener("pointerup", () => {
      if (!this.x) return;
      this.x.window_up(this.w);
      this.answer();
    });
    c.addEventListener("wheel", (e) => {
      if (!this.x) return;
      const box = c.getBoundingClientRect();
      const k = this.x.window_width() / box.width;
      // Lines or pages in some browsers, else pixels.
      const notches = -e.deltaY / (e.deltaMode === 1 ? 3 : e.deltaMode === 2 ? 1 : 100);
      if (this.x.window_wheel(this.w, (e.clientX - box.left) * k, (e.clientY - box.top) * k, notches)) e.preventDefault();
    }, { passive: false });
    c.addEventListener("dragover", (e) => {
      if (e.dataTransfer?.types.includes("Files")) e.preventDefault();
    });
    c.addEventListener("drop", (e) => {
      if (!e.dataTransfer?.files.length || !this.x) return;
      e.preventDefault();
      this.install(e.dataTransfer.files);
    });
    c.addEventListener("pointerleave", () => this.x?.window_leave(this.w));
  }

  // ---- presets: the plugin opens file dialogs here, the page has to do it with a browser's means ----

  private get text() {
    const at = this.x.window_text(this.w);
    return new Uint8Array(this.x.memory.buffer, at, this.x.window_text_len(this.w)).slice();
  }

  private set text(bytes: Uint8Array) {
    const at = this.x.window_text_new(this.w, bytes.length);
    const room = this.x.window_text_len(this.w);
    new Uint8Array(this.x.memory.buffer, at, room).set(bytes.subarray(0, room));
  }

  /** Does what a button in the window asked for. */
  private answer() {
    const what = this.x.window_request(this.w);
    if (what === 2) {
      const input = Object.assign(document.createElement("input"), { type: "file", accept: ".gnpreset,.gnpack", multiple: true });
      input.addEventListener("change", () => this.install(input.files!));
      input.click();
    } else if (what === 1 || what === 3) {
      const proposal = new TextDecoder().decode(this.text);
      const name = prompt(what === 1 ? "Name of this sound" : "Name of the pack", proposal)?.trim();
      if (!name) return;
      this.text = new TextEncoder().encode(name);
      this.x.window_save(this.w);
      const link = document.createElement("a");
      link.href = URL.createObjectURL(new Blob([this.text], { type: "application/json" }));
      link.download = name.replace(/[<>:"/\\|?*]/g, "-") + (what === 1 ? ".gnpreset" : ".gnpack");
      link.click();
      setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
    }
  }

  private async install(files: FileList) {
    for (const file of [...files]) {
      // The plugin refuses anything longer; no need to read it all.
      this.text = new Uint8Array(await file.slice(0, 5_000_000).arrayBuffer());
      this.x.window_install(this.w);
    }
  }

  /** The computer keyboard as a piano, while the demo has the focus. */
  private keys() {
    const free = (code: string) => {
      const note = this.held.get(code);
      if (note === undefined) return;
      this.held.delete(code);
      this.node?.port.postMessage({ note: [note, 0] });
    };
    this.canvas.addEventListener("keydown", (e) => {
      if (e.repeat || e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key === " ") {
        e.preventDefault();
        return void this.guard(() => this.toggle());
      }
      const key = e.code.replace("Key", "").toLowerCase();
      if (key === "z") this.octave = Math.max(24, this.octave - 12);
      if (key === "x") this.octave = Math.min(72, this.octave + 12);
      const step = KEYS.indexOf(key);
      if (key.length !== 1 || step < 0) return;
      const note = this.octave + step;
      this.held.set(e.code, note);
      this.guard(async () => {
        await this.sound();
        if (this.held.get(e.code) === note) this.node!.port.postMessage({ note: [note, 0.8] });
      });
    });
    this.canvas.addEventListener("keyup", (e) => free(e.code));
    this.canvas.addEventListener("blur", () => [...this.held.keys()].forEach(free));
  }
}

document.querySelectorAll<HTMLElement>("[data-demo]").forEach((el) => new Demo(el));
