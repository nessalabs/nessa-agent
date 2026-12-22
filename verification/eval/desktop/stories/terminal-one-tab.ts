import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, story, waitFor } from "../../src/index.ts"
import {
  openScriptedGatewayPage,
  type ScriptedGatewayHandler,
} from "../pages/scripted-gateway.ts"

const PROJECT_ID = "ch_placeeval3"
const PROJECT_NAME = "One terminal"
const TERMINAL_ID = `t_${"3".repeat(32)}`
const TAB = `.project-tabs [role="tab"][data-tab="terminal:${TERMINAL_ID}"]`
const LOOSE = '.issues-side [data-space^="~general/"]'

const project = {
  owner: { kind: "person", id: "owner" },
  channelId: PROJECT_ID,
  name: PROJECT_NAME,
  folder: "/tmp/one-terminal",
  folderMade: true,
  agent: "claude",
  model: "claude-sonnet-5",
  approvalMode: "ask",
  notes: "",
  createdAtMs: 1_000,
  coordinatorConversationId: "11111111-2222-4333-8444-555555555553",
  coordinatorOn: false,
  place: { version: 1, homeBox: null, twins: [] },
  twinOf: null,
}

const terminal = {
  terminalId: TERMINAL_ID,
  channelId: PROJECT_ID,
  title: "Build shell",
  kind: "shell",
  requestId: "req-one-terminal",
  folder: "/tmp/one-terminal",
  shell: "/bin/zsh",
  runsOn: "here",
  startedAtMs: 1_700_000_000_000,
  state: "running",
}

const answer: ScriptedGatewayHandler = (method) => {
  if (method === "channel.list")
    return { ok: true, payload: { channels: [project], complete: true } }
  if (method === "terminal.list") return { ok: true, payload: { terminals: [terminal] } }
  if (method.startsWith("terminal.")) return { ok: true, payload: {} }
  return undefined
}

async function openFromNewTab(page: Page, abort: AbortSignal): Promise<void> {
  await page
    .locator(".issues-side")
    .getByText(PROJECT_NAME, { exact: true })
    .first()
    .click({ timeout: 15_000 })
  await page.locator(".issues-add").first().click({ timeout: 15_000 })
  await page
    .locator(".project-page")
    .getByRole("combobox")
    .fill(terminal.title, { timeout: 15_000 })
  await page
    .locator('.project-new-tab-row[data-row="terminal"]', { hasText: terminal.title })
    .click({ timeout: 15_000 })
  await waitFor(
    () => page.locator(`${TAB}[aria-selected="true"]`).count(),
    (count) => count === 1,
    abort,
    "the terminal's tab to be in front",
  )
}

async function moveToRecents(page: Page): Promise<void> {
  const from = await page.locator(TAB).boundingBox()
  const recents = await page.locator("[data-recents-zone]").first().boundingBox()
  assert.ok(from && recents, "the tab and Recents are drawn")
  await page.mouse.move(from.x + from.width / 3, from.y + from.height / 2)
  await page.mouse.down()
  await page.mouse.move(from.x + 40, from.y + 60, { steps: 4 })
  await page.mouse.move(recents.x + recents.width / 2, recents.y + recents.height / 2, {
    steps: 10,
  })
  await page.mouse.up()
}

export default story(
  {
    rule: "TERM-004",
    scenario: "terminal-opened-again-has-one-tab",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort: run }) => {
    const abort = AbortSignal.any([run, AbortSignal.timeout(45_000)])
    const base = await people.owner.window("chromium")
    const scripted = await openScriptedGatewayPage(base.page, {
      now: () => 1_700_000_200_000,
      desktopHost: true,
      methods: [
        "server.health",
        "channel.list",
        "conversation.subscribeList",
        "conversation.unsubscribe",
        "terminal.list",
        "terminal.attach",
        "terminal.focus",
        "terminal.fit",
        "terminal.detach",
        "terminal.input",
        "agents.describe",
        "agents.list",
        "agents.subscribe",
        "agents.unsubscribe",
        "remote.list",
        "voice.status",
      ],
      handle: answer,
      beforeGoto: async (page) => {
        await page.addInitScript(() =>
          window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
        )
      },
    })
    try {
      const { page } = scripted
      await page.locator(".issues-side").waitFor({ timeout: 15_000 })
      await openFromNewTab(page, abort)
      assert.equal(await page.locator(LOOSE).count(), 0)

      await moveToRecents(page)
      await waitFor(
        () => page.locator(LOOSE).count(),
        (count) => count === 1,
        abort,
        "the terminal to have a row of its own in Recents",
      )

      await openFromNewTab(page, abort)
      assert.equal(
        await page.locator(LOOSE).count(),
        0,
        "the terminal is back in its project and nowhere else",
      )
      assert.equal(await page.locator(TAB).count(), 1)
      assert.deepEqual(scripted.pageErrors, [])
    } finally {
      await scripted.close()
    }
    assert.deepEqual(base.errors(), [])
  },
)
