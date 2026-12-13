import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const PUBLISHED_PATH = "outputs/dot.svg"
const NAME = "dot.svg"
const IMAGE_VIEW = "[data-image-view]"
const svg = (size: number, fill: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}"><circle cx="${size / 2}" cy="${size / 2}" r="${size / 2 - 4}" fill="${fill}"/></svg>\n`

const publishTurn = (text: string, said: string) => ({
  steps: [
    { do: "write" as const, path: PUBLISHED_PATH, text },
    {
      do: "tool" as const,
      title: "publish_file",
      call: {
        server: "nessa-agents",
        tool: "publish_file",
        arguments: { path: PUBLISHED_PATH },
      },
    },
    { do: "text" as const, chunks: [said] },
    { do: "end" as const },
  ],
})

export default story(
  {
    rule: "CHATIMG-003",
    scenario: "published-picture-opens-its-version",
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

    const field = page.getByRole("textbox", { name: "Message" }).first()
    const send = page.getByRole("button", { name: "Send" }).first()
    const pictures = page
      .locator(`[data-published-file="${NAME}"]`)
      .getByRole("button", { name: `Open ${NAME}` })

    await agent.queueTurn(publishTurn(svg(40, "#3b82f6"), "first published"))
    await field.fill("publish a small picture")
    await send.click()
    await waitFor(
      () => pictures.count(),
      (count) => count === 1,
      abort,
      "first published picture to be a button",
    )
    await agent.queueTurn(publishTurn(svg(80, "#f59e0b"), "second published"))
    await field.fill("publish it again, larger")
    await send.click()
    await waitFor(
      () => pictures.count(),
      (count) => count === 2,
      abort,
      "both published versions to be buttons",
    )

    const view = page.locator(IMAGE_VIEW)
    const shownWidth = () =>
      view
        .locator('[data-slot="file-preview-image"] img')
        .evaluate((img: HTMLImageElement) => (img.complete ? img.naturalWidth : 0))
        .catch(() => 0)
    for (const [index, width] of [
      [0, 40],
      [1, 80],
    ] as const) {
      await pictures.nth(index).click()
      await waitFor(
        async () =>
          (await view.count()) === 1 &&
          (await view.getAttribute("data-image-view")) === NAME &&
          (await shownWidth()) === width,
        (open) => open,
        abort,
        `image view to show version ${index + 1} of ${NAME}, ${width} px wide`,
      )
      await page.keyboard.press("Escape")
      await waitFor(
        () => view.count(),
        (count) => count === 0,
        abort,
        "Escape to close the image view",
      )
    }
    assert.deepEqual(window.errors(), [])
  },
)
