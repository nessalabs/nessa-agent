import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"

type NativeResizeErrors = {
  count: number
  messages: string[]
}

export default story(
  {
    rule: "RESIZE-001",
    scenario: "fit-after-delivery-without-loop-errors",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const window = await people.owner.window("chromium")
    const page = window.page

    await page.addInitScript(() => {
      const store: NativeResizeErrors = { count: 0, messages: [] }
      ;(
        globalThis as unknown as { __nativeResizeErrors?: NativeResizeErrors }
      ).__nativeResizeErrors = store
      globalThis.addEventListener("error", (event) => {
        if (typeof event.message !== "string") return
        store.count += 1
        if (store.messages.length < 20) store.messages.push(event.message.slice(0, 300))
      })
    })
    await page.reload()

    await waitFor(
      () => page.locator("[data-workspace]").count(),
      (count) => count > 0,
      abort,
      "workspace root to mount",
    )

    const originalViewport = page.viewportSize()
    try {
      for (let index = 0; index < 30; index += 1) {
        await page.setViewportSize({
          width: 360 + (index % 10) * 105,
          height: 600 + (index % 3) * 90,
        })
        await page.evaluate(
          () => new Promise<void>((done) => requestAnimationFrame(() => done())),
        )
      }
      await page.evaluate(
        () =>
          new Promise<void>((done) =>
            requestAnimationFrame(() => requestAnimationFrame(() => done())),
          ),
      )
    } finally {
      if (originalViewport) await page.setViewportSize(originalViewport)
    }

    const errors = await page.evaluate(
      () =>
        (globalThis as unknown as { __nativeResizeErrors?: NativeResizeErrors })
          .__nativeResizeErrors ?? { count: 0, messages: [] },
    )
    assert.equal(
      errors.count,
      0,
      `native resize errors: ${JSON.stringify(errors.messages)}`,
    )
    assert.deepEqual(errors.messages, [])
    assert.deepEqual(window.errors(), [])
  },
)
