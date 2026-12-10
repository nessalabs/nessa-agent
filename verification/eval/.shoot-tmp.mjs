import { chromium } from "playwright"
const out = process.argv[2]
const base = "http://127.0.0.1:1438/settings-preview.html?view=agents"
const shots = [
  ["00-list", "outdated", null, false, "light"],
  ["01-outdated", "outdated", null, "claude", "light"],
  ["02-missing", "missing", null, "claude", "light"],
  ["03-shadowed", "shadowed", null, "claude", "light"],
  ["04-ready", "ready", null, "claude", "light"],
  ["05-provisional", "provisional", null, "claude", "light"],
  ["06-pinned", "pinned", null, "claude", "light"],
  ["07-invalid", "invalid", null, "claude", "light"],
  ["08-unresolved", "unresolved", null, "claude", "light"],
  ["09-blocked", "blocked", null, "claude", "light"],
  ["10-resolving", "resolving", null, "claude", "light"],
  ["11-managed", "managed", null, "claude", "light"],
  ["12-checking", "outdated", null, "checking", "light"],
  ["13-remote-list", "missing", "devbox", false, "light"],
  ["14-remote-path", "missing", "devbox", "path", "light"],
  ["15-dark-outdated", "outdated", null, "claude", "dark"],
]
const browser = await chromium.launch()
for (const [name, claude, host, open, scheme] of shots) {
  const context = await browser.newContext({ viewport: { width: 1280, height: 820 }, deviceScaleFactor: 2, colorScheme: scheme })
  const page = await context.newPage()
  await page.goto(`${base}&claude=${claude}${host ? `&host=${host}` : ""}`)
  await page.locator(".agent-runtime-row").first().waitFor()
  if (scheme === "dark") await page.evaluate(() => document.documentElement.classList.add("dark"))
  if (open === "checking") {
    await page.locator('[data-agent-runtime="claude"]').click()
    await page.getByRole("button", { name: "Check again" }).click()
    await page.waitForTimeout(150)
  } else if (open === "path") {
    await page.locator('[data-agent-runtime="claude"]').click()
    await page.getByRole("button", { name: /Type (its|another) path/ }).first().click()
    await page.locator(".agent-runtime-path-entry input").fill("/tmp/claude")
    await page.getByRole("button", { name: "Use", exact: true }).click()
    await page.waitForTimeout(700)
  } else if (open) {
    await page.locator(`[data-agent-runtime="${open}"]`).click()
  }
  await page.waitForTimeout(450)
  await page.screenshot({ path: `${out}/${name}.png` })
  await context.close()
}
await browser.close()
