export const SAMPLES_A_SECOND = 16_000
export const LONGEST_PART = 20 * SAMPLES_A_SECOND
export const SHORTEST_PART = SAMPLES_A_SECOND / 2

export interface SoundQueue {
  readonly parts: readonly Int16Array[]
  readonly samples: number
}

export const noSound: SoundQueue = { parts: [], samples: 0 }

export function withSound(queue: SoundQueue, part: Int16Array): SoundQueue {
  return { parts: [...queue.parts, part], samples: queue.samples + part.length }
}

export function takeSound(queue: SoundQueue): {
  readonly part: Int16Array
  readonly rest: SoundQueue
} {
  const part = new Int16Array(Math.min(queue.samples, LONGEST_PART))
  const rest: Int16Array[] = []
  let filled = 0
  for (const each of queue.parts) {
    const taken = each.subarray(0, part.length - filled)
    part.set(taken, filled)
    filled += taken.length
    if (taken.length < each.length) rest.push(each.subarray(taken.length))
  }
  return { part, rest: { parts: rest, samples: queue.samples - part.length } }
}
