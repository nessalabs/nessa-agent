import { test } from "node:test"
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
