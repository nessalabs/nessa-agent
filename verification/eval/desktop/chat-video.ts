import { fileURLToPath } from "node:url"
import type { World } from "../src/index.ts"
import type { Person } from "../src/api.ts"
import { createChatInWindow } from "./pages/workspace.ts"

const FILM = fileURLToPath(
  new URL("./fixtures/chat-video/walkthrough.webm", import.meta.url),
)
export const FILM_NAME = "walkthrough.webm"
export const FILM_SECONDS = 4
export const FILM_WIDTH = 160

export async function publishFilm({
  world,
  people,
  abort,
}: {
  readonly world: World
  readonly people: Readonly<Record<string, Person>>
  readonly abort: AbortSignal
}) {
  const client = await people.owner.app()
  const agent = world.agent("codex")
  const window = await people.owner.window("chromium")
  const { page } = window
  await page.setViewportSize({ width: 1280, height: 860 })
  await createChatInWindow(
    page,
    client,
    agent,
    "open chat for a video",
    "video chat ready",
    abort,
  )

  await agent.queueTurn({
    steps: [
      { do: "run", script: `mkdir -p outputs && cp '${FILM}' outputs/`, save: "made" },
      {
        do: "tool",
        title: "publish_file",
        call: {
          server: "nessa-agents",
          tool: "publish_file",
          arguments: { path: `outputs/${FILM_NAME}` },
        },
      },
      { do: "text", chunks: ["Here is what the change does."] },
      { do: "end" },
    ],
  })
  await page.getByRole("textbox", { name: "Message" }).first().fill("show me the change")
  await page.getByRole("button", { name: "Send", exact: true }).first().click()
  return window
}
