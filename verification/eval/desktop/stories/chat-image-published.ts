import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const PUBLISHED_PATH = "outputs/dot.svg"
const NAME = "dot.svg"
const SVG =
  '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><circle cx="20" cy="20" r="16" fill="#3b82f6"/></svg>\n'

export default story(
  {
    rule: "CHATIMG-003",
    scenario: "published-picture-opens-outputs",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    await createChatInWindow(
      page,
      client,
      agent,
      "open chat for published picture check",
      "published picture check ready",
      abort,
    )

    await agent.queueTurn({
      steps: [
        { do: "write", path: PUBLISHED_PATH, text: SVG },
        {
          do: "tool",
          title: "publish_file",
          call: {
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: PUBLISHED_PATH },
          },
        },
        { do: "text", chunks: ["published"] },
        { do: "end" },
      ],
    })
    await page.getByRole("textbox", { name: "Message" }).first().fill("publish a picture")
    await page.getByRole("button", { name: "Send" }).first().click()

    const picture = page
      .locator(`[data-published-file="${NAME}"]`)
      .getByRole("button", { name: `Open ${NAME}` })
    await waitFor(
      () => picture.count(),
      (count) => count === 1,
      abort,
      "published picture to be a button",
    )
    await picture.click()

    const outputs = page.locator("[data-outputs-view]")
    await waitFor(
      async () =>
        (await outputs.count()) === 1 &&
        (await outputs
          .locator(`[data-output-row="${NAME}"][aria-current="true"]`)
          .count()) === 1,
      (open) => open,
      abort,
      `Outputs to open with ${NAME} active`,
    )

    await page.keyboard.press("Escape")
    await waitFor(
      () => outputs.count(),
      (count) => count === 0,
      abort,
      "Escape to close Outputs",
    )
    assert.deepEqual(window.errors(), [])
  },
)
