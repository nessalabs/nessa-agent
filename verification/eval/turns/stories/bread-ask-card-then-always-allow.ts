import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import {
  browserRuntimeDir,
  gateway,
  mock,
  startBrowserHost,
  story,
  waitFor,
} from "../../src/index.ts"
import type { PersonClient } from "../../src/index.ts"
import type { Page } from "playwright"
import { chat, openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

const RUNTIME = browserRuntimeDir()
const WIKI_TEXT = "Handbook: releases ship on Fridays."
const GRAPHS_TEXT = "secret-dashboard-numbers"

function readStep(save: string, tab: string, requestId: string, keepErrors = false) {
  return {
    do: "tool",
    title: "browser_read",
    call: {
      server: "nessa-agents",
      tool: "browser_read",
      arguments: { tab, requestId },
    },
    save,
    ...(keepErrors ? { keepErrors: true } : {}),
  }
}

async function answerCard(
  client: PersonClient,
  page: Page,
  conversationId: string,
  button: "Always allow reading wiki.test" | "Deny",
  abort: AbortSignal,
): Promise<string> {
  const review = await waitFor(
    async () =>
      (await client.sessions.get({ sessionId: conversationId })).permissions?.[0]
        ?.reviewId,
    (found) => found !== undefined,
    abort,
    "the read's review card to open",
  )
  assert.ok(review)
  const card = page.locator(chat.reviewCard(review)).first()
  await card.waitFor({ state: "visible", timeout: STEP_MS })
  const said = await card.innerText()
  await card
    .getByRole("button", { name: button, exact: true })
    .click({ timeout: STEP_MS })
  await waitFor(
    async () =>
      (await client.sessions.get({ sessionId: conversationId })).permissions?.some(
        (each) => each.reviewId === review,
      ) ?? false,
    (open) => !open,
    abort,
    `the card to close after ${button}`,
  )
  return said
}

type Told = { readonly event: string; readonly details?: { readonly answer?: string } }

function browserEvents(records: string): (string | undefined)[][] {
  return records
    .trimEnd()
    .split("\n")
    .map((line) => JSON.parse(line) as Told)
    .filter(({ event }) => event.startsWith("browser."))
    .map(({ event, details }) => (details?.answer ? [event, details.answer] : [event]))
}

export default story(
  {
    rule: "BREAD-005",
    scenario: "ask-card-always-allow-then-no-card",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: {
      gateway: gateway.local({ environment: { XDG_RUNTIME_DIR: RUNTIME } }),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const host = await startBrowserHost(RUNTIME, {
      access: "on",
      revision: 1,
      allowedHosts: ["wiki.test", "graphs.test"],
      tabs: [
        {
          id: 1,
          title: "Team wiki",
          site: "https://wiki.test/handbook",
          text: WIKI_TEXT,
          document: 1,
        },
        {
          id: 2,
          title: "Graphs",
          site: "https://graphs.test/board",
          text: GRAPHS_TEXT,
          document: 1,
        },
      ],
    })
    try {
      const client = await people.owner.app()
      const codex = world.agent("codex")
      const { conversationId } = await seedConversation(
        client,
        (turn) => codex.queueTurn(turn),
        "codex",
        "seed browser read conversation",
        abort,
        "ask",
      )
      const window = await people.owner.window("chromium")
      const dock = await openChat(window.page, conversationId)

      await codex.queueTurn({
        steps: [
          readStep("first", "web:1", "wiki-1"),
          readStep("second", "web:1", "wiki-2"),
          { do: "text", chunks: ["First: ${first.text} | Second: ${second.text}"] },
          { do: "end" },
        ],
      })
      const readPrompt = "read the wiki tab twice"
      const seen = await sendFromDock(client, conversationId, dock, readPrompt)
      const card = await answerCard(
        client,
        window.page,
        conversationId,
        "Always allow reading wiki.test",
        abort,
      )
      assert.ok(card.includes("wiki.test"), `the card names the site it reads: ${card}`)
      const { turn } = await waitForTurn(
        client,
        conversationId,
        seen,
        readPrompt,
        abort,
        "the two reads to finish",
      )
      assert.equal(turn.status, "completed", "both reads delivered")
      assert.equal(
        replyText(turn),
        `First: ${WIKI_TEXT} | Second: ${WIKI_TEXT}`,
        "the remembered site rule answers the second read without a card",
      )
      assert.equal(host.calls.filter((op) => op === "read").length, 2)

      await codex.queueTurn({
        steps: [
          readStep("graphs", "web:2", "graphs-1", true),
          { do: "text", chunks: ["Graphs: ${graphs.error}"] },
          { do: "end" },
        ],
      })
      const denyPrompt = "read the graphs tab"
      const seenAgain = await sendFromDock(client, conversationId, dock, denyPrompt)
      const denied = await answerCard(client, window.page, conversationId, "Deny", abort)
      assert.ok(
        denied.includes("graphs.test"),
        `the second card names its site: ${denied}`,
      )
      const { turn: deniedTurn } = await waitForTurn(
        client,
        conversationId,
        seenAgain,
        denyPrompt,
        abort,
        "the denied read to finish",
      )
      assert.equal(replyText(deniedTurn), "Graphs: denied")
      assert.ok(
        !JSON.stringify(deniedTurn).includes(GRAPHS_TEXT),
        "a denied read has no text",
      )
      assert.equal(
        host.calls.filter((op) => op === "read").length,
        2,
        "Deny reads nothing",
      )

      const records = await waitFor(
        async () =>
          readFileSync(join(world.server.namespace, "logs", "runs.log"), "utf8"),
        (text) =>
          text.includes('"answer":"denied"') && text.includes("browser.use_refused"),
        abort,
        "the denied read to be in the records",
      )
      assert.deepEqual(browserEvents(records), [
        ["browser.use_requested"],
        ["browser.asking_person"],
        ["browser.person_answered", "allowed_always"],
        ["browser.used"],
        ["browser.use_requested"],
        ["browser.used"],
        ["browser.use_requested"],
        ["browser.asking_person"],
        ["browser.person_answered", "denied"],
        ["browser.use_refused"],
      ])
      for (const site of ["wiki.test", "graphs.test"]) {
        assert.ok(!records.includes(site), `the records don't name ${site}`)
      }
    } finally {
      await host.close()
    }
  },
)
