const PART = 1600

class SoundParts extends globalThis.AudioWorkletProcessor {
  constructor() {
    super()
    this.part = new Int16Array(PART)
    this.filled = 0
    this.power = 0
  }

  process([input]) {
    const channel = input[0]
    if (!channel) return true
    for (const sample of channel) {
      const held = Math.max(-1, Math.min(1, sample))
      this.part[this.filled] = held < 0 ? held * 32_768 : held * 32_767
      this.power += held * held
      this.filled += 1
      if (this.filled < PART) continue
      const level = Math.sqrt(this.power / PART)
      this.port.postMessage({ part: this.part, level }, [this.part.buffer])
      this.part = new Int16Array(PART)
      this.filled = 0
      this.power = 0
    }
    return true
  }
}

globalThis.registerProcessor("nessa-sound-parts", SoundParts)
