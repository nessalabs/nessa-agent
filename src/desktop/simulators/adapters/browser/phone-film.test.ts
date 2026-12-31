// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { mostFilmBytes } from "../../model/film"
import { filmOf } from "./phone-film"

const stopTrack = vi.fn()
const made: Recorder[] = []
let refuses = false

class Recorder {
  static isTypeSupported = () => true
  state = "inactive"
  ondataavailable?: (event: { data: { size: number } }) => void
  onstop?: () => void
  start() {
    made.push(this)
    if (refuses) throw new DOMException("no encoder", "NotSupportedError")
    this.state = "recording"
  }
  stop() {
    this.state = "inactive"
    this.onstop?.()
  }
}

beforeEach(() => {
  refuses = false
  made.length = 0
  stopTrack.mockClear()
  vi.stubGlobal("MediaRecorder", Recorder)
  const pen = new Proxy({}, { get: () => () => {}, set: () => true })
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(pen as never)
  Object.assign(HTMLCanvasElement.prototype, {
    captureStream: () => ({ getTracks: () => [{ stop: stopTrack }] }),
  })
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  Reflect.deleteProperty(HTMLCanvasElement.prototype, "captureStream")
})

const film = (onFull = () => {}) =>
  filmOf(document.createElement("canvas"), 0, false, onFull)

it("[SIMVIEW-022|test|refused] lets go of the picture when the recorder can't start", () => {
  refuses = true
  expect(film()).toBeUndefined()
  expect(stopTrack).toHaveBeenCalledTimes(1)
})

it("[SIMVIEW-022|test|fits-a-message] says once that the video is as large as it may be", async () => {
  const onFull = vi.fn()
  const filming = film(onFull)
  const piece = (size: number) => made[0]?.ondataavailable?.({ data: { size } })
  piece(mostFilmBytes - 1)
  expect(onFull).not.toHaveBeenCalled()
  piece(1)
  piece(1)
  expect(onFull).toHaveBeenCalledTimes(1)
  await filming?.end()
  expect(stopTrack).toHaveBeenCalledTimes(1)
})
