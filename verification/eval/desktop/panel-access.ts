import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import type { Page } from "playwright"
import { gatewayHost } from "../src/desktop-host.mjs"
import type { CheckContext } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { STEP_MS } from "../turns/turns.ts"

type AccessWindow = Window & {
  __fakeHostAccess: { asked: string[]; restarts: number; reveals: number }
  __fakeHostAccessIs: (permission: string, status: string) => void
  __fakeHostGuide: (permission: string | null, stage?: string) => void
}

const COMPOSER = '.nessa-panel [data-slot="chat-composer-editor"]'
const REPLY = "Yes, I can see it."
const PLUS = ".nessa-panel [data-composer-tray-trigger]"

const accessHost = (panel: Page) =>
  panel.evaluate(() => (window as unknown as AccessWindow).__fakeHostAccess)

const macAllows = (panel: Page, permission: string) =>
  panel.evaluate((allowed) => {
    const host = window as unknown as AccessWindow
    host.__fakeHostAccessIs(allowed, "granted")
    host.__fakeHostGuide(allowed, "granted")
    host.__fakeHostGuide(null)
  }, permission)

export async function allowsAccessBeforeChatting(
  { world, people, abort }: CheckContext,
  engine: "chromium" | "webkit",
): Promise<void> {
  const served = world.gateway
  assert.ok(served, "local gateway is running")
  const beside = await people.owner.window(engine, { host: "desktop" })
  const panel = await beside.page.context().newPage()
  const errors: string[] = []
  panel.on("pageerror", (error) => errors.push(error.message))
  const button = (name: string) => panel.getByRole("button", { name, exact: true })
  try {
    await panel.setViewportSize({ width: 420, height: 760 })
    await panel.addInitScript(gatewayHost, {
      endpoint: served.url.replace(/^http/, "ws"),
      credential: readFileSync(served.appTokenFile, "utf8").trim(),
      panel: true,
      access: {
        "screen-recording": "not-granted",
        accessibility: "not-granted",
        microphone: "granted",
      },
    })
    await panel.goto(`${new URL(beside.page.url()).origin}/index.html`, {
      waitUntil: "domcontentloaded",
      timeout: 60_000,
    })

    await button("Allow Screen Recording").waitFor({ timeout: STEP_MS })
    assert.equal(await panel.getByRole("img", { name: "Allowed" }).count(), 1)
    assert.equal(
      await panel.locator(COMPOSER).isVisible(),
      false,
      "nothing to type in yet",
    )

    const macWasAsked = (permissions: string) =>
      waitFor(
        async () => (await accessHost(panel)).asked.join(),
        (asked) => asked === permissions,
        abort,
        `macOS to be asked for ${permissions}`,
      )
    await button("Not now").click()
    await panel.locator(COMPOSER).waitFor({ timeout: STEP_MS })
    const typesInComposer = () =>
      panel.evaluate(
        (composer) => document.activeElement?.closest(composer) !== null,
        COMPOSER,
      )
    await waitFor(typesInComposer, (types) => types, abort, "typing to work at once")
    await panel.evaluate(() =>
      (window as unknown as AccessWindow).__fakeHostAccessIs("microphone", "not-granted"),
    )
    await panel.evaluate(() => window.dispatchEvent(new Event("focus")))
    await waitFor(
      () => panel.evaluate(() => document.activeElement?.className),
      (name) => name === "panel-access",
      abort,
      "the keyboard to go to the list that came back by itself",
    )
    await macAllows(panel, "microphone")
    await waitFor(typesInComposer, (types) => types, abort, "typing to work again")
    await panel.locator(PLUS).click()
    await button("Allow Mac access").click()
    await waitFor(
      () => panel.evaluate(() => document.activeElement?.getAttribute("aria-label")),
      (label) => label === "Allow Screen Recording",
      abort,
      "the keyboard to go to the list",
    )

    await button("Allow Accessibility").click()
    await macWasAsked("accessibility")
    await macAllows(panel, "accessibility")
    await waitFor(
      () => panel.getByRole("img", { name: "Allowed" }).count(),
      (count) => count === 2,
      abort,
      "Accessibility to show as allowed",
    )

    await button("Allow Screen Recording").click()
    await macWasAsked("accessibility,screen-recording")
    await panel.evaluate(() =>
      (window as unknown as AccessWindow).__fakeHostGuide("screen-recording", "dropped"),
    )
    await button("Reopen Nessa Panel").click({ timeout: STEP_MS })
    await waitFor(
      async () => (await accessHost(panel)).restarts,
      (restarts) => restarts === 1,
      abort,
      "the panel to be reopened",
    )

    await panel.evaluate(() =>
      (window as unknown as AccessWindow).__fakeHostAccessIs(
        "screen-recording",
        "granted",
      ),
    )
    await panel.reload({ waitUntil: "domcontentloaded" })
    await panel.locator(COMPOSER).waitFor({ timeout: STEP_MS })
    assert.equal((await accessHost(panel)).reveals, 1, "the panel comes back by itself")
    assert.equal(await panel.locator(".panel-access").count(), 0)
    await panel.locator(PLUS).click()
    await panel.locator(".nessa-composer-tray button").first().waitFor()
    assert.equal(await button("Allow Mac access").count(), 0)
    await panel.keyboard.press("Escape")
    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: [REPLY] }, { do: "end" }],
    })
    await panel.locator(COMPOSER).click({ timeout: STEP_MS })
    await panel.keyboard.type("Can you see my screen now?")
    await panel.keyboard.press("Enter")
    await panel
      .locator("p")
      .filter({ hasText: REPLY })
      .first()
      .waitFor({ timeout: STEP_MS })
    assert.deepEqual(errors, [])
  } finally {
    await panel.close()
  }
}
