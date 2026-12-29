import assert from "node:assert/strict"
import { join } from "node:path"
import type { Page } from "playwright"
import { openChat, runTurn } from "../../desktop/artifacts.ts"
import { libraryRows } from "../../desktop/library.ts"
import { messageText } from "../../desktop/pages/composer.ts"
import { chatRow } from "../../desktop/pages/rows.ts"
import { end, publish, say, writeFile } from "../../desktop/steps/artifacts.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { repoRoot, webWindowDirectory } from "../../src/capabilities.ts"
import { realTimer } from "../../src/time.ts"
import { isEnded } from "../turns.ts"
import {
  checkWholeChats,
  fileOf,
  promptOf,
  replyOf,
  scriptsPlayed,
  type Sent,
} from "../whole-chats.ts"

const ROUNDS = 4
const CHATS = 3
const MESSAGES = 4
const STEP_MS = 30_000
const SETTLE_MS = 60_000

async function pause(ms: number, abort: AbortSignal): Promise<void> {
  await realTimer().sleep(ms, abort)
  abort.throwIfAborted()
}

function chances(seed: number): () => number {
  let state = seed % 2147483648
  return () => {
    state = (state * 1103515245 + 12345) % 2147483648
    return state / 2147483648
  }
}

async function keepWindowFilesOnDisk(page: Page): Promise<void> {
  const files = webWindowDirectory(process.env, repoRoot)
  await page.route("**/assets/*", (route) =>
    route.fulfill({ path: join(files, new URL(route.request().url()).pathname) }),
  )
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
  await dock.locator("[data-composer-field]").fill(promptOf(sent), { timeout: STEP_MS })
  await dock
    .getByRole("button", { name: "Send", exact: true })
    .click({ timeout: STEP_MS })
}

async function sendAgainWhereAsked(
  page: Page,
  chats: Iterable<string>,
): Promise<readonly string[]> {
  const shown: string[] = []
  for (const chat of chats) {
    await show(page, chat)
    shown.push(
      (await page.locator(".workspace-conversation").first().innerText()).slice(-120),
    )
    const again = page.locator("[data-unsent] [data-unsent-retry]:enabled").first()
    if ((await again.count()) > 0) await again.click({ timeout: STEP_MS })
  }
  return shown
}

export default story(
  {
    rule: "TURN-016",
    scenario: "several-chats-through-kills",
    needs: [
      "world.local",
      "agent.mock",
      "artifacts.list",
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
    await keepWindowFilesOnDisk(page)
    const sent: Sent[] = []
    const scripts: string[] = []

    for (let round = 0; round < ROUNDS; round += 1) {
      const script = `file${round}`
      await codex.queueTurn({
        steps: [
          writeFile(`outputs/${fileOf(script)}`, `# ${script}\n`),
          publish(`outputs/${fileOf(script)}`),
          say(replyOf(script)),
          end,
        ],
      })
      scripts.push(script)
      const failed = new AbortController()
      const stop = AbortSignal.any([abort, failed.signal])
      const killed = (async () => {
        await pause(chance() * 2_500, stop)
        await world.faults.kill("gateway", "SIGKILL")
        await pause(chance() * 2_000, stop)
        await world.faults.restart("gateway")
      })()
      const typed = (async () => {
        for (let at = 0; at < MESSAGES; at += 1) {
          const next = {
            chat: chats[Math.floor(chance() * CHATS)],
            name: `r${round}m${at}`,
          }
          await sendInWindow(page, next)
          sent.push(next)
          await pause(chance() * 400, stop)
        }
      })()
      try {
        await Promise.all([killed, typed])
      } catch (error) {
        failed.abort(error)
        await Promise.allSettled([killed, typed])
        throw error
      }

      owner = await people.owner.app()
      const views = await waitFor(
        async () => {
          const read = await Promise.all(
            chats.map((chat) => owner.sessions.get({ sessionId: chat })),
          )
          const taken = (each: Sent, view: (typeof read)[number]) =>
            view.messages.some((message) => message.userText === promptOf(each))
          const missing = sent.filter(
            (each) => !taken(each, read[chats.indexOf(each.chat)]),
          )
          const waiting = missing.map((each) => ({
            name: each.name,
            chat: chats.indexOf(each.chat),
            takenIn: read.flatMap((view, at) => (taken(each, view) ? [at] : [])),
          }))
          const open = read.flatMap((view) =>
            view.messages
              .filter((message) => !isEnded(message.status))
              .map(({ userText, status }) => ({ userText, status })),
          )
          const shown = await sendAgainWhereAsked(
            page,
            new Set(missing.map((each) => each.chat)),
          )
          return { waiting, open, shown, read }
        },
        ({ waiting, open }) => waiting.length === 0 && open.length === 0,
        AbortSignal.any([abort, AbortSignal.timeout(SETTLE_MS)]),
        "every message sent in the window to be taken and to end",
      )
      checkWholeChats(
        new Map(chats.map((chat, at) => [chat, views.read[at]])),
        sent,
        scripts,
        scriptsPlayed(await codex.frames(), scripts),
      )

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
        assert.equal(await page.locator("[data-unsent]").count(), 0)
        assert.equal(
          await messageText(
            shown.locator(".workspace-dock [data-composer-field]").first(),
          ),
          "",
        )
      }
      const { rows, whole } = await libraryRows(owner)
      assert.ok(whole, "the Library was read whole")
      const listed = rows.map((row) => row.artifactId)
      assert.equal(new Set(listed).size, listed.length, "the Library lists no file twice")
      assert.deepEqual(
        listed.sort(),
        views.read
          .flatMap((view) => (view.artifacts ?? []).map((file) => file.artifactId))
          .sort(),
        "the Library lists every file",
      )
    }
    const played = scriptsPlayed(await codex.frames(), scripts)
    assert.ok(
      played.some(({ published }) => published),
      "a file was published while the gateway was killed",
    )
  },
)
