import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow, sendAndExpectReply } from "../pages/workspace.ts"

const STARTUP_SCREEN = "[data-nessa-startup-screen]"
const OUTAGE_MS = 4_000
const SAMPLE_MS = 250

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

    for (let sample = 0; sample < OUTAGE_MS / SAMPLE_MS; sample += 1) {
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
      await page.waitForTimeout(SAMPLE_MS)
    }

    await waitFor(
      () => page.getByRole("button", { name: "Send again" }).count(),
      (count) => count > 0,
      abort,
      "the message sent during the outage to offer Send again",
    )

    await world.faults.flags.clear()
    await page.getByRole("button", { name: "Send again" }).first().click()
    await waitFor(
      () => page.getByText("answered after").count(),
      (count) => count > 0,
      abort,
      "the message sent again to be answered once the store is back",
    )
    await sendAndExpectReply(page, agent, "after the outage", "still signed in", abort)
    assert.equal(await page.locator(STARTUP_SCREEN).count(), 0)
  },
)
