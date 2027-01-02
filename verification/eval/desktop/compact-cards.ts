import assert from "node:assert/strict"
import { FIRST_PAGE_MS, startPreviewServer } from "../enterprise/preview-server.ts"
import type { CheckContext } from "../src/index.ts"

const PANELS = [
  { width: 420, tallest: "narrowest" },
  { width: 340, tallest: "narrower" },
] as const
const CARD_WIDTH = 336
const STEP_MS = 20_000

const cards = [
  {
    page: "timer=running",
    card: ".timer-card",
    narrowest: 64,
    narrower: 112,
    control: 36,
    buttons: 2,
  },
  {
    page: "timer=day-long",
    card: ".timer-card",
    narrowest: 64,
    narrower: 112,
    control: 36,
    buttons: 2,
  },
  {
    page: "timer=rang-long",
    card: ".timer-card",
    narrowest: 64,
    narrower: 112,
    control: 36,
    buttons: 2,
  },
  {
    page: "message=written",
    card: "[data-view]",
    narrowest: 164,
    narrower: 184,
    control: 28,
    buttons: 3,
  },
  {
    page: "message=shared",
    card: "[data-view]",
    narrowest: 184,
    narrower: 204,
    control: 28,
    buttons: 3,
  },
]

export async function compactCards(
  engine: "chromium" | "webkit",
  { people, abort }: CheckContext,
) {
  const preview = await startPreviewServer(abort)
  try {
    const window = await people.owner.window(engine)
    try {
      const browser = window.page.context().browser()
      assert.ok(browser, "browser handle available")
      for (const { width, tallest } of PANELS) {
        const context = await browser.newContext({ viewport: { width, height: 760 } })
        try {
          const page = await context.newPage()
          for (const { page: shown, card, control, buttons, ...most } of cards) {
            await page.goto(
              new URL(`/tray-preview.html?quiet&${shown}`, preview.url).href,
              {
                timeout: FIRST_PAGE_MS,
              },
            )
            const drawn = page.locator(card).first()
            await drawn.waitFor({ timeout: STEP_MS })
            await page.evaluate(() => document.fonts.ready.then(() => undefined))
            const at = `${shown} at ${width}`
            const measured = await drawn.evaluate((node) => {
              const edges = (each: Element) => {
                const { left, right, top, bottom, width, height } =
                  each.getBoundingClientRect()
                return { left, right, top, bottom, width, height }
              }
              return {
                card: edges(node),
                spills: node.scrollWidth - node.clientWidth,
                buttons: [...node.querySelectorAll("button")]
                  .map(edges)
                  .filter((each) => each.width > 0),
              }
            })
            assert.ok(measured.card.width <= CARD_WIDTH, `${at}: card too wide`)
            assert.ok(measured.card.right <= width, `${at}: card leaves the panel`)
            assert.ok(
              measured.card.height <= most[tallest],
              `${at}: ${measured.card.height} tall`,
            )
            assert.ok(measured.spills <= 0, `${at}: words spill by ${measured.spills}`)
            assert.ok(measured.buttons.length >= buttons, `${at}: a button is missing`)
            for (const [index, button] of measured.buttons.entries()) {
              assert.ok(button.height >= control, `${at}: a ${button.height} tall button`)
              assert.ok(
                button.left >= measured.card.left &&
                  button.right <= measured.card.right &&
                  button.bottom <= measured.card.bottom,
                `${at}: a button leaves its card`,
              )
              for (const other of measured.buttons.slice(index + 1))
                assert.ok(
                  button.right <= other.left ||
                    other.right <= button.left ||
                    button.bottom <= other.top ||
                    other.bottom <= button.top,
                  `${at}: two buttons overlap`,
                )
            }
          }
        } finally {
          await context.close()
        }
      }
    } finally {
      await window.close()
    }
  } finally {
    await preview.close()
  }
}
