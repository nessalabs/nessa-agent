import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow, sendAndExpectReply } from "../pages/workspace.ts"

const STARTUP_SCREEN = "[data-nessa-startup-screen]"

export default story(
  {
    rule: "NDEV-062",
    scenario: "the-window-stays-signed-in-through-a-store-outage",
    needs: ["world.local", "world.window.chromium", "agent.mock", "fault.flags"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page
    const signedInAt = page.url()

    await createChatInWindow(
      page,
      client,
      agent,
      "before the outage",
      "ready before",
      abort,
    )

    await world.faults.flags.set(["access-unavailable"])
    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["answered after"] }, { do: "end" }],
    })
    const field = page.getByRole("textbox", { name: "Message" }).first()
    await field.fill("sent during the outage")
    await page.getByRole("button", { name: "Send" }).first().click()

    await waitFor(
      async () => {
        assert.equal(
          await page.locator(STARTUP_SCREEN).count(),
          0,
          "a store outage does not drop the window to the startup screen",
        )
        assert.equal(
          page.url(),
          signedInAt,
          "a store outage does not send the window to sign in",
        )
        assert.ok(
          (await page.getByText("ready before").count()) > 0,
          "the open chat stays on screen while the store cannot answer",
        )
        return page.getByRole("button", { name: "Send again" }).count()
      },
      (count) => count > 0,
      abort,
      "the message sent during the outage to offer Send again, with the window still signed in",
    )

    await world.faults.flags.clear()
    const sendAgain = page.locator("[data-unsent] [data-unsent-retry]").first()
    await waitFor(
      async () => {
        if ((await sendAgain.count()) > 0) await sendAgain.click({ timeout: 10_000 })
        return page.getByText("answered after").count()
      },
      (count) => count > 0,
      abort,
      "the message sent again to be answered once the window is connected again",
    )
    await sendAndExpectReply(page, agent, "after the outage", "still signed in", abort)
    assert.equal(await page.locator(STARTUP_SCREEN).count(), 0)
    assert.equal(
      await page
        .locator('.workspace-message[data-role="user"]')
        .filter({ hasText: "sent during the outage" })
        .count(),
      1,
      "the message sent during the outage went once",
    )
  },
)
