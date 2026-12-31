import { gatewayHost } from "../../../src/desktop-host.mjs"

const NEITHER = {
  "screen-recording": "not-granted",
  accessibility: "not-granted",
  microphone: "granted",
}

const accessScreen = (name, height, act = {}) => ({
  name: `panel-access-${name}`,
  page: "/index.html",
  ready: "html",
  size: { width: 420, height },
  open: async (page) => {
    const isDark = await page.evaluate(() =>
      document.documentElement.classList.contains("dark"),
    )
    await page.emulateMedia({ colorScheme: isDark ? "dark" : "light" })
    await page.addInitScript(gatewayHost, {
      endpoint: null,
      credential: null,
      panel: true,
      access: NEITHER,
    })
    await page.reload({ waitUntil: "domcontentloaded" })
    await page.locator(".panel-access").waitFor()
    await page.evaluate(act.guide ?? (() => {}))
    if (act.until) await page.locator(act.until).waitFor()
    await page.waitForTimeout(300)
  },
  sources: [
    "src/panel/ui/access-view.",
    "src/panel/ui/use-panel-access.ts",
    "src/panel/model/access.ts",
  ],
})

export const screens = [
  accessScreen("missing", 760),
  accessScreen("short", 320),
  accessScreen("reopen", 760, {
    guide: () => window.__fakeHostGuide("screen-recording", "dropped"),
    until: '[data-state="reopen"]',
  }),
]
