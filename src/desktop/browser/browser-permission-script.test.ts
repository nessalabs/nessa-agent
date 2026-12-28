import { readFileSync } from "node:fs"
import { expect, it, vi } from "vitest"

const key = "0f0e0d0c"
const source = readFileSync("src-tauri/src/browser-page.js", "utf8")
  .replace("__NESSA_CHANNEL__", '"abc"')
  .replace("__NESSA_SETTLING__", JSON.stringify(key))
  .replace("__NESSA_LONGEST__", "300")

type Settle = (key: string, request: string, allow: boolean) => void
type Ask = { prompt: string; request: string }

function pageWithDevices() {
  const recorded = vi.fn(async (constraints: unknown) => ({ constraints }))
  const placed = vi.fn()
  const watched = vi.fn(() => 41)
  const cleared = vi.fn()
  const pasted = vi.fn(async () => "words")
  class MediaDevices {
    getUserMedia(constraints: unknown) {
      return recorded(constraints)
    }
  }
  class Geolocation {
    getCurrentPosition(success: (at: string) => void) {
      placed()
      success("here")
    }
    watchPosition() {
      return watched()
    }
    clearWatch(id: number) {
      cleared(id)
    }
  }
  class Clipboard {
    read() {
      return pasted()
    }
    readText() {
      return pasted()
    }
  }
  const page = {
    mediaDevices: new MediaDevices(),
    geolocation: new Geolocation(),
    clipboard: new Clipboard(),
  }
  const asks: Ask[] = []
  const frame = {
    ipc: { postMessage: (text: string) => asks.push(JSON.parse(text) as Ask) },
    addEventListener: () => undefined,
    requestAnimationFrame: () => 0,
    getComputedStyle: () => ({}),
    setInterval: () => 0,
    clearInterval: () => undefined,
  } as Record<PropertyKey, unknown>
  frame.top = {}
  new Function("window", "document", "navigator", "location", "Notification", source)(
    frame,
    { addEventListener: () => undefined },
    page,
    new URL("https://news.example.com/"),
    undefined,
  )
  return {
    page,
    frame,
    asks,
    recorded,
    placed,
    watched,
    cleared,
    pasted,
    answer: (allow: boolean, request = asks.at(-1)?.request ?? "") =>
      (frame.nessaBrowserSettle as Settle)(key, request, allow),
  }
}

it("[BROWSER-040|unit|asks-first] asks the person however the page reaches the camera, the microphone, its place and the clipboard", async () => {
  const at = pageWithDevices()
  const { mediaDevices, geolocation, clipboard } = at.page
  const kind = <T extends object>(value: T) => Object.getPrototypeOf(value) as T
  const sound = kind(mediaDevices).getUserMedia.call(mediaDevices, { audio: true })
  kind(geolocation).getCurrentPosition.call(geolocation, () => undefined)
  kind(geolocation).watchPosition.call(geolocation)
  const text = kind(clipboard).readText.call(clipboard)
  const items = clipboard.read()
  expect(at.asks.map((each) => each.prompt)).toEqual([
    "microphone",
    "location",
    "location",
    "clipboard",
    "clipboard",
  ])
  for (const native of [at.recorded, at.placed, at.watched, at.pasted])
    expect(native).not.toHaveBeenCalled()
  for (const { request } of at.asks) at.answer(request === "1", request)
  expect(await sound).toEqual({ constraints: { audio: true, video: false } })
  await expect(text).rejects.toThrow("Not allowed")
  await expect(items).rejects.toThrow("Not allowed")
  for (const native of [at.placed, at.watched, at.pasted])
    expect(native).not.toHaveBeenCalled()
})

it("[BROWSER-040|unit|page-cannot-answer] takes an answer from the host alone", () => {
  const at = pageWithDevices()
  const kept = Map.prototype.get
  const seen: unknown[] = []
  Map.prototype.get = function (each) {
    const found = kept.call(this, each) as unknown
    seen.push(found)
    return found
  }
  try {
    void at.page.mediaDevices.getUserMedia({ audio: true })
    for (const name of Reflect.ownKeys(at.frame)) {
      if (name === "ipc") continue
      const each = at.frame[name]
      if (typeof each !== "function") continue
      each("1", true)
      each("", "1", true)
      each(undefined, "1", true)
      expect(String(each)).not.toContain(key)
    }
    expect(at.recorded).not.toHaveBeenCalled()
    expect(Reflect.set(at.frame, "nessaBrowserSettle", vi.fn())).toBe(false)
    at.answer(true)
    expect(at.recorded).toHaveBeenCalledOnce()
    expect(seen).toEqual([])
  } finally {
    Map.prototype.get = kept
  }
})

it("[BROWSER-040|unit|asked-is-recorded] records only what the person was asked about", async () => {
  const at = pageWithDevices()
  let reads = 0
  const both = at.page.mediaDevices.getUserMedia({
    video: true,
    get audio() {
      return reads++ > 0
    },
  })
  expect(at.asks.map((each) => each.prompt)).toEqual(["camera"])
  at.answer(true)
  expect(await both).toEqual({ constraints: { video: true, audio: false } })
})

it("[BROWSER-040|unit|watch] watches its place after a yes and stops when the page clears it", () => {
  const at = pageWithDevices()
  const { geolocation } = at.page as unknown as { geolocation: Geolocation }
  const heard = () => undefined
  const early = geolocation.watchPosition(heard)
  geolocation.clearWatch(early)
  at.answer(true)
  expect(at.watched).not.toHaveBeenCalled()
  const id = geolocation.watchPosition(heard)
  at.answer(true)
  expect(at.watched).toHaveBeenCalledOnce()
  geolocation.clearWatch(id)
  geolocation.clearWatch(id)
  expect(at.cleared.mock.calls).toEqual([[41]])
})
