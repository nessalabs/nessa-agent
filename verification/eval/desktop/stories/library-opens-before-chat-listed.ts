import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { runTurn } from "../artifacts.ts"
import { openLibrary, waitForCards } from "../pages/library.ts"
import { makeChannel } from "../stores.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const ASK = "publish the plan"

export default story(
  {
    rule: "LIBRARY-027",
    scenario: "opens-before-its-chat-is-listed",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "artifacts.list",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const channelId = await makeChannel(owner, randomUUID())
    const chat = randomUUID()
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened

    let holding = true
    let listFollow: string | undefined
    const held: (() => void)[] = []
    await page.routeWebSocket(/.*/, (socket) => {
      const server = socket.connectToServer()
      socket.onMessage((message) => {
        const frame = JSON.parse(String(message)) as {
          readonly method?: string
          readonly params?: { readonly followId?: string }
        }
        if (frame.method === "sessions.followList") listFollow = frame.params?.followId
        server.send(message)
      })
      server.onMessage((message) => {
        const text = String(message)
        const frame = JSON.parse(text) as {
          readonly event?: string
          readonly payload?: { readonly followId?: string }
        }
        const listsTheChat =
          frame.event === "follows.changed" &&
          listFollow !== undefined &&
          frame.payload?.followId === listFollow &&
          text.includes(chat)
        if (holding && listsTheChat) held.push(() => socket.send(message))
        else socket.send(message)
      })
    })
    await page.reload()
    await page.locator(".library-entry").first().waitFor()
    await page.locator("[data-nessa-connecting]").waitFor({ state: "detached" })

    await owner.sessions.create({
      sessionId: chat,
      agent: "codex",
      projectId: channelId,
    })
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      ASK,
      [writeFile("outputs/plan.md", "# The plan\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
    await waitFor(
      () => held.length,
      (count) => count > 0,
      abort,
      "the gateway to list the new chat to the window",
    )

    await openLibrary(page)
    await waitForCards(page, ["plan.md"], abort, "the new chat's artifact")
    await page.locator('[data-library-card="plan.md"] .library-card-open').click()
    const plan = page
      .locator("[data-artifact-view]")
      .getByRole("heading", { name: "The plan", exact: true, level: 1 })
    await plan.waitFor({ timeout: 15_000 })
    const said = page.getByText(ASK, { exact: true })
    assert.equal(await said.count(), 0, "the window has not heard of the chat yet")
    const reply = page.locator("[data-chat-views-side]").getByRole("textbox")
    assert.equal(await reply.count(), 0, "no chat beside it while the window has none")

    holding = false
    for (const send of held.splice(0)) send()
    await waitFor(
      () => said.count(),
      (count) => count > 0,
      abort,
      "the chat to arrive beside the artifact",
    )
    await reply.waitFor()
    await page.locator('[data-artifact-action="comments"]').click()
    await page.getByRole("button", { name: "Ask agent" }).first().waitFor()
    assert.ok(await plan.isVisible(), "the artifact stays open when its chat arrives")
    assert.deepEqual(opened.errors(), [])
  },
)
