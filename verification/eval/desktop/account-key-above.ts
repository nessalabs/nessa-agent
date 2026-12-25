import assert from "node:assert/strict"
import type { CheckContext, WindowEngine } from "../src/api.ts"
import { waitFor } from "../src/index.ts"

const HIDDEN = '[aria-hidden="true"]'

export async function approvalAboveAnArtifact(
  engine: WindowEngine,
  { people, abort }: Pick<CheckContext, "people" | "abort">,
) {
  const base = await people.owner.window(engine)
  const page = await base.page.context().newPage()
  page.setDefaultTimeout(20_000)
  const { promise: opened, resolve: letItCome } = Promise.withResolvers<void>()
  try {
    await page.route(/\/approve-dialog-[^/]*\.js$/, async (route) => {
      await opened
      await route.continue()
    })
    await page.setViewportSize({ width: 1280, height: 860 })
    await page.goto(new URL("/desktop.html?cloud=library-approve", base.page.url()).href)
    await page.locator('[data-artifact-chip]:has-text("Trip planner")').first().click()
    const artifact = page.locator("[data-artifact-view]")
    await artifact.waitFor()
    await waitFor(
      () =>
        page
          .locator(HIDDEN)
          .filter({ has: page.locator("[data-artifact-chip]") })
          .count(),
      (count) => count > 0,
      abort,
      "the open artifact to hide the chat behind it",
    )
    const approval = page.locator("[data-account-key-approve]")
    assert.equal(await approval.count(), 0, "the question comes after the artifact")
    letItCome()
    const named = page.getByRole("dialog", { name: /^Approve .+\?$/ })
    await named.waitFor()
    await named.getByRole("button", { name: "Approve", exact: true }).click()
    await waitFor(
      () => approval.count(),
      (count) => count === 0,
      abort,
      "the question to close once it is answered",
    )
    assert.equal(await artifact.count(), 1, "the artifact stays open")
  } finally {
    letItCome()
    await page.close()
  }
  assert.deepEqual(base.errors(), [])
}
