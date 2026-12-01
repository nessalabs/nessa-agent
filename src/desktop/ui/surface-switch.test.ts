import { describe, expect, it } from "vitest"
import { switchSurface, type SurfacePage } from "./surface-switch"

/** A page whose view transitions are recorded: when the change ran, and whether inside one. */
function page() {
  const seen: string[] = []
  const made: SurfacePage = {
    startViewTransition(update) {
      seen.push("photograph")
      update()
      seen.push("photograph again")
      return { finished: Promise.resolve() }
    },
  }
  return { made, seen }
}

describe("a switch between two live views", () => {
  it("makes the change between the two pictures of one transition", async () => {
    const { made, seen } = page()
    await switchSurface(
      () => seen.push("change"),
      made,
      () => false,
    )
    expect(seen).toEqual(["photograph", "change", "photograph again"])
  })

  it("lands at once with reduced motion, with no transition", async () => {
    const { made, seen } = page()
    await switchSurface(
      () => seen.push("change"),
      made,
      () => true,
    )
    expect(seen).toEqual(["change"])
  })

  it("lands at once where the webview has no view transitions", async () => {
    const seen: string[] = []
    await switchSurface(
      () => seen.push("change"),
      {},
      () => false,
    )
    expect(seen).toEqual(["change"])
  })

  it("resolves even when the transition is skipped", async () => {
    const skipped: SurfacePage = {
      startViewTransition(update) {
        update()
        return { finished: Promise.reject(new Error("skipped")) }
      },
    }
    await expect(
      switchSurface(
        () => {},
        skipped,
        () => false,
      ),
    ).resolves.toBeUndefined()
  })
})
