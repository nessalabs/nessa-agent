// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest"
import { drawOnCanvas } from "./phone-picture"
import type { AskedStill, ReadStill } from "./still-reader"

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

it("[SIMVIEW-027|test|drawn] draws the JPEG that the worker read, and reads none on the page", async () => {
  const picture = { width: 2_007, height: 2_853, close: vi.fn() }
  const drawImage = vi.fn()
  const onPage = vi.fn()
  vi.stubGlobal("createImageBitmap", onPage)
  vi.stubGlobal(
    "Worker",
    class {
      onmessage?: (event: { data: ReadStill }) => void
      postMessage({ number }: AskedStill) {
        this.onmessage?.({
          data: { number, picture: picture as unknown as ImageBitmap },
        })
      }
      terminate() {}
    },
  )
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({
    drawImage,
  } as never)
  const onPainted = vi.fn()
  const drawn = drawOnCanvas(document.createElement("canvas"), {
    turnOf: () => 0,
    onSize: () => {},
    onPainted,
  })
  await drawn.draw({ kind: "still", bytes: new Uint8Array([1]) })
  drawn.close()
  expect(drawImage).toHaveBeenCalledWith(picture, 0, 0)
  expect(onPainted).toHaveBeenCalledWith({ width: 2_007, height: 2_853 })
  expect(picture.close).toHaveBeenCalledOnce()
  expect(onPage).not.toHaveBeenCalled()
})
