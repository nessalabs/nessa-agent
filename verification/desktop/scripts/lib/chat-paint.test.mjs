import { test } from "node:test"
import { readFile } from "node:fs/promises"
import assert from "node:assert/strict"
import { armPaint, summarize } from "./chat-paint.mjs"

test("a five-second miss stays above every observed latency in the rank", () => {
  const samples = [{ peerPaintMs: 100 }, { peerPaintMs: 200 }, { peerPaintMs: null }]
  assert.deepEqual(summarize(samples, 150), {
    samples: 3,
    missesAt5s: 1,
    withinTarget: 1,
    targetMs: 150,
    p50: 200,
    p95: null,
    p99: null,
  })
  assert.equal(summarize([], 150).p50, null)
})

test(
  "a marked reply can span visible text nodes",
  {
    skip: !process.env.NESSA_CHAT_PAINT_BROWSER,
  },
  async () => {
    const { chromium } = await import("playwright")
    const browser = await chromium.launch({
      executablePath:
        process.env.NESSA_CHAT_PAINT_BROWSER === "bundled"
          ? undefined
          : process.env.NESSA_CHAT_PAINT_BROWSER,
    })
    try {
      const page = await browser.newPage()
      await page.setContent("<p>part-<span>unique</span></p>")
      const frames = () =>
        page.evaluate(
          () =>
            new Promise((resolve) =>
              requestAnimationFrame(() =>
                requestAnimationFrame(() => requestAnimationFrame(resolve)),
              ),
            ),
        )
      for (const style of ["display:none", "visibility:hidden", "opacity:0", ""]) {
        await page.locator("span").evaluate((el, style) => {
          el.style.cssText = style
        }, style)
        await page.evaluate(armPaint, {
          marker: "part-unique",
          selector: "p",
          slot: "reply",
        })
        await frames()
        const paint = await page.evaluate(() => window.__chatPaintSlots.reply.paint)
        assert.equal(paint !== null, style === "")
      }
    } finally {
      await browser.close()
    }
  },
)

for (const engine of ["chromium", "webkit"]) {
  test(
    `new user text is visible at the start of its transcript rise in ${engine}`,
    { skip: !process.env.NESSA_CHAT_PAINT_BROWSER },
    async () => {
      const executablePath = process.env.NESSA_CHAT_PAINT_BROWSER
      const css = await readFile(
        new URL(
          "../../../../src/desktop/workspace/ui/transcript/transcript.css",
          import.meta.url,
        ),
        "utf8",
      )
      const { launch } = await import("./browser.mjs")
      const browser =
        engine === "chromium" && executablePath !== "bundled"
          ? await (await import("playwright")).chromium.launch({ executablePath })
          : await launch(engine, { channel: "bundled" })
      try {
        const page = await browser.newPage()
        await page.setContent(`
          <style>${css}</style>
          <main class="workspace-transcript-inner"
                style="--desktop-slow: 240ms; --desktop-out: ease; animation: none">
            <div data-virtual-row>
              <div class="workspace-message" data-role="user" data-new>
                <p>Message from a person</p>
              </div>
            </div>
            <div data-virtual-row>
              <div class="workspace-message" data-role="agent" data-new>
                <p>Reply from an agent</p>
              </div>
            </div>
          </main>
        `)
        const animationState = () =>
          page.locator(".workspace-message").evaluateAll((rows) =>
            rows.map((row) => {
              const style = getComputedStyle(row)
              const translation = new DOMMatrixReadOnly(style.transform).m42
              return [style.opacity, translation, row.getAnimations().length]
            }),
          )
        await page.locator(".workspace-message").evaluateAll(async (rows) => {
          for (const row of rows) {
            const [animation] = row.getAnimations()
            animation.pause()
            await animation.ready
            animation.currentTime = 0
          }
        })
        assert.deepEqual(await animationState(), [
          ["1", 8, 1],
          ["0", 8, 1],
        ])
        await page.evaluate(() => {
          document.documentElement.dataset.motion = "reduced"
        })
        assert.deepEqual(await animationState(), [
          ["1", 0, 0],
          ["1", 0, 0],
        ])
      } finally {
        await browser.close()
      }
    },
  )
}
