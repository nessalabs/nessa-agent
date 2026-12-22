import assert from "node:assert/strict"
import type { Page } from "playwright"
import type { ConversationView } from "@nessa/client"
import { openChat, runTurn } from "../../desktop/artifacts.ts"
import { libraryRows } from "../../desktop/library.ts"
import { chatRow } from "../../desktop/pages/rows.ts"
import { end, publish, say, writeFile } from "../../desktop/steps/artifacts.ts"
import type { AgentHandle } from "../../src/api.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { isEnded } from "../turns.ts"

const ROUNDS = 4
const CHATS = 3
const MESSAGES = 4
const STEP_MS = 30_000
const SETTLE_MS = 60_000

interface Sent {
  readonly chat: string
  readonly name: string
}

const pause = (ms: number) => new Promise((done) => setTimeout(done, ms))
const promptOf = ({ name }: Sent) => `Prompt ${name}.`
const spoken = (view: ConversationView) =>
  view.messages.flatMap((each) => each.parts.map((part) => part.text ?? "")).join("")

function chances(seed: number): () => number {
  let state = seed % 2147483648
  return () => {
    state = (state * 1103515245 + 12345) % 2147483648
    return state / 2147483648
  }
}

async function show(page: Page, chat: string): Promise<void> {
  await chatRow(page, chat).first().click({ timeout: STEP_MS })
  await chatRow(page, chat)
    .and(page.locator('[aria-current="page"], [aria-selected="true"]'))
    .first()
    .waitFor({ timeout: STEP_MS })
}

async function sendInWindow(page: Page, sent: Sent): Promise<void> {
  await show(page, sent.chat)
  const dock = page.locator(".workspace-conversation .workspace-dock")
  await dock.locator("textarea").fill(promptOf(sent), { timeout: STEP_MS })
  await dock
    .getByRole("button", { name: "Send", exact: true })
    .click({ timeout: STEP_MS })
}

async function queueFile(agent: AgentHandle, name: string): Promise<void> {
  const steps = [
    writeFile(`outputs/${name}.md`, `# ${name}\n`),
    publish(`outputs/${name}.md`),
    say(`Reply ${name}.`),
    end,
  ]
  await agent.queueTurn({ steps }).catch((error: unknown) => {
    if (!String(error).includes("has not played the turn queued before")) throw error
  })
}

async function sendAgainWhereAsked(page: Page, chats: Iterable<string>): Promise<void> {
  for (const chat of chats) {
    await show(page, chat)
    const again = page.locator("[data-unsent-retry]:enabled").first()
    if ((await again.count()) > 0) await again.click({ timeout: STEP_MS })
  }
}

function checkRecords(
  chats: readonly string[],
  views: readonly ConversationView[],
  sent: readonly Sent[],
): void {
  for (const each of sent) {
    const holding = views.flatMap((view, at) =>
      view.messages
        .filter((message) => message.userText === promptOf(each) && !message.resumedFrom)
        .map(() => chats[at]),
    )
    assert.deepEqual(holding, [each.chat], `${promptOf(each)} is in its own chat once`)
    const said = views.filter((view) => spoken(view).includes(`Reply ${each.name}.`))
    const filed = views.filter((view) =>
      (view.artifacts ?? []).some((file) => file.name === `${each.name}.md`),
    )
    assert.ok(said.length <= 1 && filed.length <= 1, `${each.name} is in one chat`)
    if (said.length === 1) assert.deepEqual(filed, said, `${each.name}.md is beside it`)
  }
}

export default story(
  {
    rule: "TURN-016",
    scenario: "several-chats-through-kills",
    needs: [
      "world.local",
      "agent.mock",
      "artifact.library",
      "fault.kill",
      "world.window.chromium",
      "world.window.host",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, seed, abort }) => {
    const chance = chances(seed)
    const codex = world.agent("codex")
    let owner = await people.owner.app()
    const chats: string[] = []
    for (let at = 0; at < CHATS; at += 1) {
      const chat = await openChat(owner)
      await runTurn(owner, codex, chat, `Chat ${at}`, [], "Ready.", abort)
      chats.push(chat)
    }
    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window
    const sent: Sent[] = []

    for (let round = 0; round < ROUNDS; round += 1) {
      const killed = (async () => {
        await pause(chance() * 2_500)
        await world.faults.kill("gateway", "SIGKILL")
        await pause(chance() * 2_000)
        await world.faults.restart("gateway")
      })()
      const typed = (async () => {
        for (let at = 0; at < MESSAGES; at += 1) {
          const next = {
            chat: chats[Math.floor(chance() * CHATS)],
            name: `r${round}m${at}`,
          }
          await queueFile(codex, next.name)
          await sendInWindow(page, next)
          sent.push(next)
          await pause(chance() * 400)
        }
      })()
      await Promise.all([killed, typed])

      owner = await people.owner.app()
      const views = await waitFor(
        async () => {
          const read = await Promise.all(
            chats.map((chat) => owner.conversation.read(chat)),
          )
          const missing = sent.filter(
            (each) =>
              !read[chats.indexOf(each.chat)].messages.some(
                (message) => message.userText === promptOf(each),
              ),
          )
          await sendAgainWhereAsked(page, new Set(missing.map((each) => each.chat)))
          return { read, missing }
        },
        ({ read, missing }) =>
          missing.length === 0 &&
          read.every((view) => view.messages.every((each) => isEnded(each.status))),
        AbortSignal.any([abort, AbortSignal.timeout(SETTLE_MS)]),
        "every message sent in the window to be taken and to end",
      )
      checkRecords(chats, views.read, sent)

      for (const chat of chats) {
        await show(page, chat)
        const latest = sent.filter((each) => each.chat === chat).slice(-2)
        const shown = page.locator(".workspace-conversation")
        await waitFor(
          () =>
            Promise.all(
              latest.map((each) =>
                shown.getByText(promptOf(each), { exact: true }).count(),
              ),
            ),
          (counts) => counts.every((count) => count === 1),
          AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)]),
          `the window to show ${latest.map(promptOf).join(" and ")} once`,
        )
        assert.equal(await page.locator("[data-unsent-retry]").count(), 0)
        assert.equal(
          await shown.locator(".workspace-dock textarea").first().inputValue(),
          "",
        )
      }
      const { rows, whole } = await libraryRows(owner)
      assert.ok(whole, "the Library was read whole")
      assert.deepEqual(
        rows.map((row) => row.artifactId).sort(),
        views.read
          .flatMap((view) => (view.artifacts ?? []).map((file) => file.artifactId))
          .sort(),
        "the Library lists each file once",
      )
    }
  },
)
