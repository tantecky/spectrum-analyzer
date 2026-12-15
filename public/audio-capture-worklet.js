// Captures mono PCM from the microphone in fixed-size blocks and forwards the
// samples to the Rust analyzer. Render quanta are 128 frames; blocks are 1024
// frames (about 21 ms at 48 kHz), which keeps message overhead low.
//
// The output is deliberately silent: the node is connected to the destination
// only so the audio graph keeps pulling input, without echoing the microphone.

const BLOCK_SIZE = 1024;

class SpectrumCaptureProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.block = new Float32Array(BLOCK_SIZE);
    this.offset = 0;
  }

  process(inputs, outputs) {
    const output = outputs[0];
    if (output) {
      for (const channel of output) {
        channel.fill(0);
      }
    }

    const input = inputs[0];
    const channel = input && input[0];
    if (!channel) {
      return true;
    }

    for (let i = 0; i < channel.length; i += 1) {
      this.block[this.offset] = channel[i];
      this.offset += 1;
      if (this.offset === BLOCK_SIZE) {
        const block = this.block;
        this.port.postMessage(block, [block.buffer]);
        this.block = new Float32Array(BLOCK_SIZE);
        this.offset = 0;
      }
    }
    return true;
  }
}

registerProcessor("spectrum-capture", SpectrumCaptureProcessor);
