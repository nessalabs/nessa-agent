import { afterEach, expect, it, vi } from "vitest"

interface Told {
  readonly part: Int16Array
  readonly level: number
  readonly isLast: boolean
}
interface Processor {
  readonly port: { onmessage: () => void }
  process(inputs: Float32Array[][]): boolean
}

afterEach(() => {
  vi.unstubAllGlobals()
  vi.resetModules()
})

async function worklet() {
  const told: Told[] = []
  let Parts: (new () => Processor) | undefined
  vi.stubGlobal(
    "AudioWorkletProcessor",
    class {
      port = { postMessage: (message: Told) => void told.push(message) }
    },
  )
  vi.stubGlobal("registerProcessor", (_: string, made: new () => Processor) => {
    Parts = made
  })
  // @ts-expect-error The worklet is a script with nothing to import.
  await import("./sound-worklet.js")
  if (!Parts) throw new Error("the worklet registered nothing")
  return { parts: new Parts(), told }
}
const frame = () => [[new Float32Array(128).fill(0.5)]]
const samples = (told: readonly Told[]) =>
  told.reduce((total, { part }) => total + part.length, 0)

it("hands over a part shorter than a full one when it is asked for the rest", async () => {
  const { parts, told } = await worklet()
  for (let index = 0; index < 12; index += 1) parts.process(frame())
  expect(told).toEqual([])
  parts.port.onmessage()
  expect(samples(told)).toBe(12 * 128)
  expect(told.at(-1)).toMatchObject({ isLast: true, level: 0.5 })
})

it("hands over each sample once", async () => {
  const { parts, told } = await worklet()
  for (let index = 0; index < 30; index += 1) parts.process(frame())
  expect(told.map(({ part, isLast }) => [part.length, isLast])).toEqual([
    [1600, false],
    [1600, false],
  ])
  parts.port.onmessage()
  expect(samples(told)).toBe(30 * 128)
  parts.port.onmessage()
  expect(samples(told)).toBe(30 * 128)
  expect(told.at(-1)).toMatchObject({ isLast: true })
})
