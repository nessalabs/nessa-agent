import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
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

function navigateStep(save: string, document: string, requestId: string) {
  return {
    do: "tool",
    title: "browser_navigate",
    call: {
      server: "nessa-agents",
      tool: "browser_navigate",
      arguments: {
        tab: "web:1",
        url: "https://wiki.test/next",
        document,
        requestId,
      },
    },
    save,
  }
}

function actStep(
  save: string,
  site: string,
  tab: string,
  document: string,
  requestId: string,
) {
  return {
    do: "tool",
    title: "browser_act",
    call: {
      server: "nessa-agents",
      tool: "browser_act",
      arguments: {
        tab,
        site,
        document,
        requestId,
        steps: [{ kind: "click", element: 1 }],
      },
    },
    save,
  }
}

async function openCards(client: PersonClient, conversationId: string): Promise<number> {
  return (
    (await client.sessions.get({ sessionId: conversationId })).permissions?.length ?? 0
  )
}

async function alwaysAllow(
  client: PersonClient,
  page: Page,
  conversationId: string,
  abort: AbortSignal,
): Promise<void> {
  const review = await waitFor(
    async () =>
      (await client.sessions.get({ sessionId: conversationId })).permissions?.[0]
        ?.reviewId,
    (found) => found !== undefined,
    abort,
    "the click's review card to open",
  )
  assert.ok(review)
  const permission = await client.chat.readReview({
    sessionId: conversationId,
    reviewId: review,
  })
  assert.equal(permission.browser?.tool, "browser_act")
  assert.equal(permission.browser?.site, "wiki.test")
  assert.equal(permission.browser?.tab, "web:1")
  assert.deepEqual(
    (permission.browser?.steps ?? []).map((step) => [step.kind, step.element]),
    [["click", 1]],
  )
  assert.deepEqual(
    permission.options.map((option) => option.label),
    ["Allow once", "Always allow on wiki.test", "Deny"],
    "Always allow names the site the rule saves",
  )
  const card = page.locator(chat.reviewCard(review)).first()
  await card.waitFor({ state: "visible", timeout: STEP_MS })
  const head = (await card.locator(".workspace-approval-head").textContent()) ?? ""
  assert.match(head, /Codex wants to click .* on wiki\.test/, `card head: ${head}`)
  await card
    .getByRole("button", { name: "Always allow on wiki.test", exact: true })
    .click({ timeout: STEP_MS })
}

export default story(
  {
    rule: "BRIDGE-001",
    scenario: "acts-follow-the-access-level",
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
          text: "",
          document: 1,
        },
        {
          id: 2,
          title: "Graphs",
          site: "https://graphs.test/board",
          text: "",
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
        "seed an auto browser chat",
        abort,
        "auto",
      )
      const window = await people.owner.window("chromium")
      const dock = await openChat(window.page, conversationId)

      await codex.queueTurn({
        steps: [
          navigateStep("opened", "doc:1", "nav-1"),
          { do: "text", chunks: ["Opened: ${opened.outcome}"] },
          { do: "end" },
        ],
      })
      const openPrompt = "open the next wiki page"
      const seenOpen = await sendFromDock(client, conversationId, dock, openPrompt)
      const { turn: opened } = await waitForTurn(
        client,
        conversationId,
        seenOpen,
        openPrompt,
        abort,
        "Auto to open the page",
      )
      assert.equal(replyText(opened), "Opened: ok", "Auto opens a page without a card")
      assert.equal(await openCards(client, conversationId), 0)
      assert.deepEqual(
        host.calls.filter((op) => op === "navigate" || op === "act"),
        ["navigate"],
      )

      await codex.queueTurn({
        steps: [
          actStep("first", "wiki.test", "web:1", "doc:2", "act-1"),
          actStep("second", "wiki.test", "web:1", "doc:2", "act-2"),
          {
            do: "text",
            chunks: [
              "First: ${first.outcome} ${first.asked} | Second: ${second.outcome}",
            ],
          },
          { do: "end" },
        ],
      })
      const clickPrompt = "click the wiki button twice"
      const seenClick = await sendFromDock(client, conversationId, dock, clickPrompt)
      await alwaysAllow(client, window.page, conversationId, abort)
      const { turn: clicked } = await waitForTurn(
        client,
        conversationId,
        seenClick,
        clickPrompt,
        abort,
        "the two clicks to finish",
      )
      assert.equal(
        replyText(clicked),
        "First: ok allowed_always | Second: ok",
        "Auto asks before the first click, and the remembered site answers the second",
      )
      const folded = window.page.locator(".workspace-approval-folded").first()
      await folded.waitFor({ state: "visible", timeout: STEP_MS })
      assert.match(
        (await folded.textContent()) ?? "",
        /You allowed Codex to use wiki\.test from now on/,
      )
      assert.equal(host.calls.filter((op) => op === "act").length, 2)

      const rules = await client.sessions.listPermissionRules({
        requestId: randomUUID(),
      })
      assert.ok(
        rules.items.some(
          (rule) =>
            rule.tool === "browser_act" &&
            rule.reach === "site" &&
            rule.target === "wiki.test",
        ),
        `Always allow keeps clicking on wiki.test: ${JSON.stringify(rules.items)}`,
      )

      const { conversationId: fullId } = await seedConversation(
        client,
        (turn) => codex.queueTurn(turn),
        "codex",
        "seed a full access browser chat",
        abort,
        "full",
      )
      const fullDock = await openChat(window.page, fullId)
      await codex.queueTurn({
        steps: [
          actStep("graphs", "graphs.test", "web:2", "doc:1", "act-3"),
          { do: "text", chunks: ["Graphs: ${graphs.outcome}"] },
          { do: "end" },
        ],
      })
      const fullPrompt = "click on the graphs tab"
      const seenFull = await sendFromDock(client, fullId, fullDock, fullPrompt)
      const { turn: full } = await waitForTurn(
        client,
        fullId,
        seenFull,
        fullPrompt,
        abort,
        "Full access to click",
      )
      assert.equal(replyText(full), "Graphs: ok", "Full access clicks without a card")
      assert.equal(await openCards(client, fullId), 0)
      assert.equal(host.calls.filter((op) => op === "act").length, 3)
    } finally {
      await host.close()
    }
  },
)
