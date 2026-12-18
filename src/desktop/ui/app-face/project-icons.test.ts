import { describe, expect, it, vi } from "vitest"
import { dominantHue, ProjectIcons } from "./project-icons"

const pixels = (rgb: [number, number, number], count = 64, alpha = 255) =>
  Array.from({ length: count }, () => [...rgb, alpha]).flat()

describe("project icons", () => {
  it("reads the hue of a coloured icon and none of a grey one", () => {
    expect(dominantHue(pixels([255, 0, 0]))).toBe(29)
    expect(dominantHue(pixels([0, 0, 255]))).toBeGreaterThan(250)
    expect(dominantHue(pixels([128, 128, 128]))).toBeNull()
    expect(dominantHue(pixels([255, 0, 0], 64, 0))).toBeNull()
  })

  it("asks a project's gateway once, and again only after a failed ask", async () => {
    const icons = new ProjectIcons(() => Promise.resolve(30))
    const load = vi
      .fn()
      .mockRejectedValueOnce(new Error("gone"))
      .mockResolvedValue("data:x")
    icons.ask("p", load)
    icons.ask("p", load)
    await vi.waitFor(() => expect(load).toHaveBeenCalledTimes(1))
    await Promise.resolve()
    icons.ask("p", load)
    await vi.waitFor(() => expect(icons.peek("p")).toEqual({ src: "data:x", hue: 30 }))
    icons.ask("p", load)
    expect(load).toHaveBeenCalledTimes(2)
  })

  it("forgets icons of projects that are gone and asks again when they come back", async () => {
    const icons = new ProjectIcons(() => Promise.resolve(null))
    const load = vi.fn().mockResolvedValue("data:x")
    icons.ask("p", load)
    await vi.waitFor(() => expect(icons.peek("p")).toBeDefined())
    icons.forget(() => false)
    expect(icons.peek("p")).toBeUndefined()
    icons.ask("p", load)
    expect(load).toHaveBeenCalledTimes(2)
  })
})
