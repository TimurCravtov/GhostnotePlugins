// The sound of a plugin in the browser's audio thread. Speaks the audio_* functions that every
// plugin's src/web.rs exports.
class PluginProcessor extends AudioWorkletProcessor {
  constructor({ processorOptions: { bytes, params } }) {
    super();
    this.x = new WebAssembly.Instance(new WebAssembly.Module(bytes), {}).exports;
    this.h = this.x.audio_new(sampleRate);
    params.forEach((v, id) => this.x.audio_param(this.h, id, v));
    this.blocks = 0;
    this.phrase = null; // [start, length, note, velocity]...
    this.at = 0; // seconds into the phrase
    this.offs = []; // [seconds left, note]
    this.port.onmessage = ({ data }) => this.receive(data);
  }

  receive({ param, note, phrase, stop }) {
    if (param) this.x.audio_param(this.h, param[0], param[1]);
    if (note) this.x.audio_note(this.h, note[0], note[1]);
    if (phrase || stop) {
      for (const [, n] of this.offs) this.x.audio_note(this.h, n, 0);
      this.offs = [];
      this.phrase = phrase ?? null;
      this.at = 0;
    }
  }

  play(seconds) {
    this.offs = this.offs.filter((o) => {
      o[0] -= seconds;
      if (o[0] <= 0) this.x.audio_note(this.h, o[1], 0);
      return o[0] > 0;
    });
    if (!this.phrase) return;
    const { notes, length } = this.phrase;
    for (let i = 0; i < notes.length; i += 4) {
      if (notes[i] >= this.at && notes[i] < this.at + seconds) {
        this.x.audio_note(this.h, notes[i + 2], notes[i + 3]);
        this.offs.push([notes[i + 1], notes[i + 2]]);
      }
    }
    this.at += seconds;
    if (this.at >= length) this.at -= length;
  }

  process(_inputs, [[left, right]]) {
    this.play(left.length / sampleRate);
    this.x.audio_process(this.h, left.length);
    const buffer = this.x.memory.buffer;
    left.set(new Float32Array(buffer, this.x.audio_left(this.h), left.length));
    right?.set(new Float32Array(buffer, this.x.audio_right(this.h), right.length));
    // About 60 times a second is all the window can show.
    if (++this.blocks % 6 === 0) {
      this.port.postMessage(new Float32Array(buffer, this.x.audio_view(this.h), this.x.view_len()).slice());
    }
    return true;
  }
}

registerProcessor("ghostnote-plugin", PluginProcessor);
