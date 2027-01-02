import { gatewayHost } from "../../../src/desktop-host.mjs"
import { css } from "../selectors.mjs"

const withHost = async (page) => {
  const isDark = await page.evaluate(() =>
    document.documentElement.classList.contains("dark"),
  )
  await page.emulateMedia({ colorScheme: isDark ? "dark" : "light" })
  await page.addInitScript(gatewayHost, { endpoint: null, credential: null, panel: true })
  await page.addInitScript(() => {
    navigator.mediaDevices.getUserMedia = async () =>
      new AudioContext().createMediaStreamDestination().stream
  })
  await page.reload({ waitUntil: "domcontentloaded" })
  return isDark
}

const LONG = "A long question goes on about many things. ".repeat(9)

const barScreen = (name, act, seen = true) => ({
  name: `ask-${name}`,
  page: "/ask.html",
  ready: "html",
  size: { width: 420, height: 280 },
  open: async (page) => {
    await withHost(page)
    await page.waitForFunction(() => window.__fakeHostHold?.("held", false) > 0)
    await page.evaluate(() => window.__fakeHostHold("cancelled"))
    await page.waitForTimeout(300)
    await page.evaluate(act.before ?? (() => {}))
    await page.evaluate((shown) => window.__fakeHostHold("held", shown), seen)
    await page.locator(".ask-bar > *").waitFor()
    if (act.words)
      await page.evaluate((settled) => {
        window.__fakeHostSpeech.words = { settled, open: "and the end" }
      }, act.words)
    if (act.words) await page.getByText("and the end").waitFor()
    await page.evaluate(act.after ?? (() => {}))
    await page.waitForTimeout(300)
  },
  sources: ["src/ask/", "ask.html", "src/dictation/ui/wave.tsx"],
})

const missing = () => window.__fakeHostSpeechModel({ kind: "missing", problem: null })

const settingsScreen = (id, category, sources) => ({
  name: `settings-${id}`,
  page: "/settings-preview.html",
  ready: css.settings,
  size: { width: 1440, height: 900 },
  open: async (page) => {
    const isDark = await withHost(page)
    await page.locator(css.settings).first().waitFor()
    await page.evaluate(
      (dark) => document.documentElement.classList.toggle("dark", dark),
      isDark,
    )
    await page.getByRole("tab", { name: "General", exact: true }).click()
    await page.locator(css.settingsCategory, { hasText: category }).click()
    const row = page.locator(`[data-setting="${id}"]`)
    await row.waitFor()
    await row.scrollIntoViewIfNeeded()
  },
  sources: sources.map((name) => `src/desktop/settings/ui/${name}.tsx`),
})

export const screens = [
  barScreen("listening", {}),
  barScreen("words", { words: "Is this answer right? Check the steps" }),
  barScreen("long", { words: LONG }),
  barScreen("no-picture", { words: "Is this answer right?" }, false),
  barScreen("getting-speech-ready", {
    before: missing,
    after: () =>
      window.__fakeHostSpeechModel({ kind: "getting", received: 40, total: 100 }),
  }),
  barScreen("notice", {
    before: missing,
    after: () =>
      window.__fakeHostSpeechModel({ kind: "missing", problem: "unreachable" }),
  }),
  settingsScreen("hold-to-ask", "Workspace", ["ask-keys-row", "workspace-tab"]),
  settingsScreen("card-text-size", "Appearance", ["card-text-size", "appearance-tab"]),
]
