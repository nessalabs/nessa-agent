import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import type { Page } from "playwright"
import { gatewayHost } from "../src/desktop-host.mjs"
import { serveAppSandbox } from "../src/host-window.ts"
import { STEP_MS } from "../turns/turns.ts"

const MESSAGES = '[data-slot="chat-tabs-messages"]'
const LIST_ROW = "[data-slot=conversation-history-item]"
const COMPOSER = '.nessa-panel [data-slot="chat-composer-editor"]'

export async function openPanel(
  beside: Page,
  served: { readonly url: string; readonly appTokenFile: string } | undefined,
  title: string,
) {
  assert.ok(served, "local gateway is running")
  const panel = await beside.context().newPage()
  const errors: string[] = []
  panel.on("pageerror", (error) => errors.push(error.message))
  await panel.setViewportSize({ width: 420, height: 760 })
  await serveAppSandbox(panel)
  await panel.addInitScript(gatewayHost, {
    endpoint: served.url.replace(/^http/, "ws"),
    credential: readFileSync(served.appTokenFile, "utf8").trim(),
    panel: true,
  })
  await panel.goto(`${new URL(beside.url()).origin}/index.html`, {
    waitUntil: "domcontentloaded",
    timeout: 60_000,
  })
  await panel.locator(MESSAGES).click({ timeout: STEP_MS })
  const row = panel.locator(LIST_ROW).filter({ hasText: title })
  await row.first().click({ timeout: STEP_MS })
  const composer = panel.locator(COMPOSER)
  const type = async (text: string, key: string) => {
    await composer.click({ timeout: STEP_MS })
    await panel.keyboard.type(text)
    await panel.keyboard.press(key)
  }
  return { panel, errors, composer, type }
}
