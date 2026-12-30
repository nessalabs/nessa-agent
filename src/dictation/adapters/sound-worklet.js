const PART = 1600

class SoundParts extends globalThis.AudioWorkletProcessor {
  constructor() {
    super()
    this.part = new Int16Array(PART)
    this.filled = 0
    this.power = 0
    this.port.onmessage = () => this.send(true)
  }

  send(isLast) {
    const part = this.part.slice(0, this.filled)
    const level = Math.sqrt(this.power / Math.max(this.filled, 1))
    this.port.postMessage({ part, level, isLast }, [part.buffer])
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
      if (this.filled === PART) this.send(false)
    }
    return true
  }
}

globalThis.registerProcessor("nessa-sound-parts", SoundParts)
