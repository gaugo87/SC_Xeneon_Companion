// The audio context resamples the microphone to 24 kHz. Send 32 ms mono blocks.
class VoiceCapture extends AudioWorkletProcessor {
  constructor() {
    super()
    this.block = new Int16Array(768)
    this.offset = 0
  }
  process(inputs) {
    const samples = inputs[0]?.[0]
    if (!samples) return true
    for (const x of samples) {
      this.block[this.offset++] = Math.max(-32768, Math.min(32767, Math.round(x * 32768)))
      if (this.offset === this.block.length) {
        this.port.postMessage(this.block, [this.block.buffer])
        this.block = new Int16Array(768)
        this.offset = 0
      }
    }
    return true
  }
}
registerProcessor("voice-capture", VoiceCapture)
