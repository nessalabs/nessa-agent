import assert from "node:assert/strict"
import type { SessionView } from "@nessa/client/internal"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { makeChannel, sendFromHome } from "../pages/channels.ts"
import { chat, openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  isEnded,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

const HIDDEN = "Unposted words"

const post = (text: string, save = "posted") => ({
  do: "tool",
  title: "post_message",
  call: { server: "nessa-agents", tool: "post_message", arguments: { text } },
  save,
  keepErrors: true,
})
const say = (...chunks: string[]) => ({ do: "text", chunks })
const end = { do: "end" }

export default story(
  {
    rule: "POST-003",
    scenario: "lead-chat-shows-only-posts",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      agents: { claude: mock.claude(), codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const codex = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page
    const made = await makeChannel(page, client, { name: "eval-posts" }, abort)
    const leadId = made.coordinatorSessionId
    assert.ok(typeof leadId === "string")
    const pane = page.locator(chat.focusedPane)
    const shows = (text: string) =>
      pane.getByText(text).first().waitFor({ state: "visible", timeout: STEP_MS })
    const preview = async () =>
      JSON.stringify(
        (await client.sessions.list()).items.find((each) => each.sessionId === leadId),
      )

    await claude.queueTurn({
      steps: [
        say(`${HIDDEN} while it looks.`),
        post("Three things are open."),
        say(`${HIDDEN} after the post.`),
        end,
      ],
    })
    const asked = "what is open"
    assert.equal(await sendFromHome(page, client, asked, abort), leadId)
    const first = await waitForTurn(
      client,
      leadId,
      new Set(),
      asked,
      abort,
      "the lead's posting turn to complete",
    )
    assert.equal(first.view.postsOnly, true)
    assert.deepEqual(first.view.tools, [])
    assert.equal(replyText(first.turn), "Three things are open.")
    await shows("Three things are open.")

    const dock = await openChat(page, leadId)
    await claude.queueTurn({
      steps: [
        {
          do: "tool",
          title: "create_thread",
          call: {
            server: "nessa-agents",
            tool: "create_thread",
            arguments: { message: "quiet work", agent: "codex" },
          },
          save: "quiet",
        },
        {
          do: "tool",
          title: "create_thread",
          call: {
            server: "nessa-agents",
            tool: "create_thread",
            arguments: { message: "loud work", agent: "codex" },
          },
          save: "loud",
        },
        say("Two threads are on it."),
        end,
      ],
    })
    await codex.queueTurn({ steps: [say("quiet work is done"), end] })
    await codex.queueTurn({ steps: [say("loud work is done"), end] })
    await claude.queueTurn({
      steps: [
        say(`${HIDDEN} about the first report.`),
        post("One of them found a bug."),
        end,
      ],
    })
    await claude.queueTurn({ steps: [say(`${HIDDEN} about the second report.`), end] })
    const work = "start the work"
    const seen = await sendFromDock(client, leadId, dock, work)
    const handed = await waitForTurn(
      client,
      leadId,
      seen,
      work,
      abort,
      "the lead's turn that only replies to complete",
    )
    assert.equal(replyText(handed.turn), "Two threads are on it.")

    const woken = (view: SessionView) =>
      view.messages.filter(
        (each) => !seen.has(each.turnId) && each.turnId !== handed.turn.turnId,
      )
    const after = await waitFor(
      () => client.sessions.get({ sessionId: leadId }),
      (view) =>
        woken(view).length === 2 && woken(view).every((each) => isEnded(each.status)),
      abort,
      "both reports to wake the lead",
    )
    assert.deepEqual(
      woken(after).map((each) => [each.userText, each.agent, replyText(each)]),
      [
        ["", undefined, "One of them found a bug."],
        ["", undefined, ""],
      ],
    )
    await shows("One of them found a bug.")
    await shows("Two threads are on it.")
    const shown = await pane.innerText()
    for (const hidden of [HIDDEN, "[Thread report]", "Agent report from", "post_message"])
      assert.equal(shown.includes(hidden), false, `the lead chat shows ${hidden}`)
    assert.ok((await preview())?.includes("One of them found a bug."))

    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed an ordinary chat",
      abort,
    )
    await codex.queueTurn({
      steps: [post("not here", "refused"), say("Refused: ${refused.error}"), end],
    })
    const ordinary = "post in an ordinary chat"
    const ordinaryDock = await openChat(page, conversationId)
    const before = await sendFromDock(client, conversationId, ordinaryDock, ordinary)
    const refused = await waitForTurn(
      client,
      conversationId,
      before,
      ordinary,
      abort,
      "the ordinary chat's turn to complete",
    )
    assert.equal(refused.view.postsOnly, undefined)
    assert.ok(replyText(refused.turn).includes("Refused: chat_shows_everything"))
    assert.deepEqual(window.errors(), [])
  },
)
