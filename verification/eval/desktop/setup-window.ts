import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gatewayHost } from "../src/desktop-host.mjs"

export type SetupStartup =
  | { revision: number; state: "ready" }
  | { revision: number; state: "starting"; step: "preparing" }
  | { revision: number; state: "failed"; message: string }

export async function withSetupWindow(
  base: { page: Page },
  startup: SetupStartup,
  readiness: Readonly<Record<string, string>>,
  run: (page: Page) => Promise<void>,
): Promise<void> {
  const page = await base.page.context().newPage()
  const errors: string[] = []
  page.on("pageerror", (error) => errors.push(error.message))
  try {
    await page.route("**/onboarding/agents", (route) =>
      route.fulfill({
        contentType: "application/json",
        body: JSON.stringify({
          agents: Object.entries(readiness).map(([id, answer]) => ({
            id,
            readiness: answer,
          })),
        }),
      }),
    )
    await page.addInitScript(gatewayHost, {
      endpoint: "ws://127.0.0.1:9",
      credential: "unused",
      setup: true,
      startup,
    })
    await page.setViewportSize({ width: 860, height: 600 })
    await page.goto(new URL("/index.html?surface=setup", base.page.url()).href)
    await run(page)
    assert.deepEqual(errors, [])
  } finally {
    await page.close()
  }
}

export function report(page: Page, startup: SetupStartup): Promise<unknown> {
  return page.evaluate(
    (next) =>
      (
        window as unknown as { __fakeHostStartup(startup: unknown): unknown }
      ).__fakeHostStartup(next),
    startup,
  )
}
