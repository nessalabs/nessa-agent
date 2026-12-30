import { gatewayHost } from "../../../src/desktop-host.mjs"

const NEAR = { x: 200, y: 200 }

const cardScreen = (name, face, { at = NEAR, after } = {}) => ({
  name: `card-${name}`,
  page: "/card.html",
  ready: "html",
  size: { width: 480, height: 420 },
  open: async (page) => {
    await page.addInitScript(gatewayHost, {
      endpoint: null,
      credential: null,
      panel: true,
    })
    await page.reload({ waitUntil: "domcontentloaded" })
    await page.waitForFunction(() => window.__fakeHostListening?.("nessa://card") > 0)
    await page.evaluate(
      ([shown, spot]) => window.__fakeHostShowCard(shown, spot),
      [face, at],
    )
    await page.locator(".screen-card-in[data-in] .screen-card").waitFor()
    await page.evaluate(() => {
      document.body.style.background = "#8b8f98"
    })
    await after?.(page)
    await page.waitForTimeout(300)
  },
  sources: ["src/card/", "card.html"],
})

const line = (text, copy = null) => ({ kind: "line", text, copy })
const question = (choices, more = {}) => ({
  kind: "question",
  question:
    choices.length === 3 ? "How should I answer?" : "Which size do you usually wear?",
  choices,
  picked: null,
  isFailed: false,
  ...more,
})

const SIZES = ["S", "M", "L", "XL"].map((label) => ({ label, means: `Size ${label}.` }))
const WORDS = ["Small", "Medium", "Large", "Huge"].map((label) => ({
  label,
  means: `Size ${label}.`,
}))
const REPLIES = [
  { label: "Say yes", means: "Accept and ask where to meet." },
  { label: "Say no", means: "Decline kindly, without a reason." },
  { label: "Suggest Friday", means: "Offer Friday at six instead." },
]
const over = (name) => async (page) => {
  await page.getByRole("button", { name }).hover()
}

export const screens = [
  cardScreen("line", line("This button sends the form, so check the date first.")),
  cardScreen(
    "line-copy",
    line("Paste this into the terminal.", "git restore --staged ."),
    {
      after: over("Copy"),
    },
  ),
  cardScreen("copied", line("Paste this into the terminal.", "git restore --staged ."), {
    after: async (page) => {
      await page.getByRole("button", { name: "Copy" }).click()
      await page.getByRole("button", { name: "Copied" }).waitFor()
    },
  }),
  cardScreen("short", question(SIZES), { after: over("M") }),
  cardScreen("words", question(WORDS), { after: over("Medium") }),
  cardScreen("picked", question(SIZES, { picked: "M" })),
  cardScreen("long", question(REPLIES), { after: over("Say no") }),
  cardScreen("failed", question(REPLIES, { isFailed: true })),
  cardScreen("corner", line("The tax is already in this total."), {
    at: { x: 900, y: 900 },
    after: async (page) => page.mouse.move(100, 70),
  }),
]
