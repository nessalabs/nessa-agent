import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "BUILDUI-002",
    scenario: "invite-a-builder-then-merge-and-publish-in-the-window",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const base = await people.owner.window("chromium", { host: "desktop" })
    const page = await base.page.context().newPage()
    const errors: string[] = []
    page.on("pageerror", (error) => errors.push(error.message))
    const shows = (words: string) =>
      waitFor(
        () => page.getByText(words, { exact: true }).first().isVisible(),
        (visible) => visible,
        abort,
        `"${words}" to show`,
      )
    const press = (name: string) =>
      page.getByRole("button", { name, exact: true }).first().click()
    const openTrip = async (cloud: string) => {
      await page.goto(new URL(`/desktop.html?cloud=${cloud}`, base.page.url()).href)
      await page.locator('[data-artifact-chip]:has-text("Trip planner")').first().click()
    }
    const share = () => page.locator('[data-artifact-action="publish"]').first().click()

    try {
      await page.setViewportSize({ width: 1280, height: 860 })

      await openTrip("build-builders")
      await share()
      await press("All settings")
      await page.getByRole("tab", { name: "Builders" }).click()
      const builders = page.getByRole("list", { name: "Builders" })
      await page.getByLabel("Invite a builder by email").fill("ana@example.com")
      await press("Invite")
      await shows("ana@example.com")
      await press("Remove Maya")
      await waitFor(
        () => builders.locator(".publish-row-name").allTextContents(),
        (names) => names.join() === "Sam,ana@example.com",
        abort,
        "Maya to leave the list and the invited builder to stay",
      )

      await openTrip("build-merge")
      await share()
      await press("Merge…")
      await shows("Maya published first")
      assert.equal(await page.getByRole("button", { name: /^Publish/ }).count(), 0)
      await press("Merge with agent")
      await shows("Both changes are in")
      await press("Publish version 5")
      await shows("Version 5 is live.")
      await waitFor(
        () => page.getByText("Both changes are in", { exact: true }).count(),
        (count) => count === 0,
        abort,
        "the two-changes box to close",
      )

      await openTrip("build-draft")
      const strip = page.getByRole("group", { name: "Draft" })
      await strip.getByRole("button", { name: "Publish draft" }).click()
      await waitFor(
        () => strip.count(),
        (count) => count === 0,
        abort,
        "the strip to go once the draft is published",
      )
      await share()
      await shows("Version 4 is live.")
      assert.deepEqual(errors, [])
    } finally {
      await page.close()
    }
    assert.deepEqual(base.errors(), [])
  },
)
