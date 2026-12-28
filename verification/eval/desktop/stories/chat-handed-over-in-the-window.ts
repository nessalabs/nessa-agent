import assert from "node:assert/strict"
import type { Page } from "playwright"
import { sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor, World } from "../../src/index.ts"
import { waitForTurn } from "../../turns/turns.ts"
import { PretendInvitations } from "../pretend-invitations.ts"
import { walkThroughSignIn } from "../sign-in-answer.ts"

const HANDED_MS = 150_000
const SOON_MS = 15_000
const FIRST = "Begin with Ana."
const THERE = "Go on with Ben."
const BAR = "[data-handover-bar]"
const DIALOG = "[data-handover-dialog]"

const needs = [
  "world.local",
  "world.window.chromium",
  "world.window.host",
  "agent.mock",
  "agent.mock.claude",
] as const
const shape = {
  gateway: gateway.local(),
  agents: { codex: mock.codex(), claude: mock.claude() },
}

async function computerOf(
  world: Pick<World, "server" | "person" | "agent">,
  config: string,
  abort: AbortSignal,
) {
  await world.server.restart({
    env: {
      NESSA_CLOUD_APP: config,
      ANTHROPIC_API_KEY: "sk-ant-made-up-0123456789-abcdef-0",
    },
  })
  const client = await world.person("owner").app()
  await client.account.createVault({ passphrase: "eval pass phrase" })
  const { signIn } = await client.cloud.signIn()
  assert.ok(signIn?.url !== undefined)
  await walkThroughSignIn(signIn.url)
  await waitFor(
    () => client.cloud.getStatus(),
    ({ state }) => state === "connected",
    abort,
    "the pretend Nessa Cloud to be connected",
  )
  const { code } = await client.account.createVaultRecoveryCode()
  await client.account.confirmVaultRecoveryCode({ code })
  await client.cloud.createAccountKey({}, { requestId: "make" })
  const claude = world.agent("claude")
  const open = async (layout: "columns" | "issues") => {
    const handle = await world.person("owner").window("chromium", { host: "desktop" })
    await handle.page.evaluate(
      (id) => window.localStorage.setItem("nessa.desktop.workspace-layout", id),
      layout,
    )
    await handle.page.reload()
    await handle.page.setViewportSize({ width: 1280, height: 860 })
    return handle
  }
  return { client, claude, open }
}

const side = (page: Page) => page.locator(".issues-side")
const bar = (page: Page) => page.locator(BAR)
const composer = (page: Page) => page.getByRole("textbox", { name: "Message" }).first()

async function pick(page: Page, item: string) {
  await page.getByRole("button", { name: "Pane Actions" }).first().click()
  await page.getByRole("menuitem", { name: item }).click()
}

const reads = (page: Page, text: string) =>
  page
    .locator("[data-pane-key]")
    .getByText(text)
    .filter({ visible: true })
    .first()
    .waitFor({ timeout: HANDED_MS })

const stands = (page: Page, text: string) =>
  bar(page).filter({ hasText: text }).waitFor({ timeout: SOON_MS })

export default story(
  {
    rule: "HANDOVER-016",
    scenario: "a-person-hands-a-chat-over-and-gets-it-back",
    needs: [...needs],
    world: shape,
  },
  async ({ world, abort }) => {
    const theirs = await World.start({ needs: [...needs], ...shape })
    const cloud = new PretendInvitations()
    const accounts = [
      await cloud.person("ana", world.server.directory),
      await cloud.person("ben", theirs.server.directory),
    ] as const
    try {
      const [ana, ben] = await Promise.all([
        computerOf(world, accounts[0].config, abort),
        computerOf(theirs, accounts[1].config, abort),
      ])
      const { items: agents } = await ana.client.agents.list()
      const claude = agents.find(({ agent }) => agent === "claude")
      assert.ok(claude)
      const { project } = await ana.client.projects.create({
        name: "Trip",
        agent: "claude",
        model: claude.defaultModel,
        coordinator: false,
      })
      const sessionId = crypto.randomUUID()
      await ana.client.sessions.create({
        sessionId,
        agent: "claude",
        projectId: project.projectId,
      })
      await ana.claude.queueTurn({
        steps: [{ do: "text", chunks: ["Ana's answer"] }, { do: "end" }],
      })
      await sendText(ana.client, sessionId, FIRST)
      await waitForTurn(ana.client, sessionId, new Set(), FIRST, abort, FIRST)
      await ben.client.projects.create({
        name: "Work",
        agent: "claude",
        model: claude.defaultModel,
        coordinator: false,
      })
      const windows = [await ana.open("columns"), await ben.open("issues")] as const
      const [hers, his] = [windows[0].page, windows[1].page]
      await hers.getByRole("button", { name: "Trip", exact: true }).click()
      await hers.locator(`[data-session-row$="${sessionId}"]`).first().click()
      await composer(hers).waitFor()
      await side(his).getByText("Work", { exact: true }).click()
      await his.locator(".issues-add").first().click()
      const tile = his.locator(".project-new-tab-tiles button", { hasText: "Handoffs" })
      await his.locator(".project-new-tab-tiles").waitFor()
      assert.equal(await tile.count(), 0)

      await pick(hers, "Hand Off…")
      const dialog = hers.locator(DIALOG)
      await dialog.getByText("The chat and its messages. Files stay here.").waitFor()
      const username = dialog.getByRole("textbox", { name: "Username" })
      await username.fill("cyd")
      await username.press("Enter")
      await dialog.getByText("Nobody on Nessa is called cyd.").waitFor()
      await username.fill("ben")
      await username.press("Enter")
      await stands(hers, "Waiting for ben")
      await dialog.waitFor({ state: "detached" })
      assert.equal(await composer(hers).count(), 0)
      await reads(hers, FIRST)

      await tile.waitFor({ timeout: SOON_MS })
      await tile.click()
      const ask = his.locator("[data-handover-ask]")
      await ask.getByText(/^ana · /).waitFor()
      await ask.getByRole("button", { name: "Answer" }).click()
      await his.getByRole("menuitem", { name: "Accept" }).click()
      await composer(his).waitFor({ timeout: HANDED_MS })
      await reads(his, FIRST)
      await stands(hers, "Handed off to ben")

      await ben.claude.queueTurn({
        steps: [{ do: "text", chunks: ["Ben's answer"] }, { do: "end" }],
      })
      await composer(his).fill(THERE)
      await his.getByRole("button", { name: "Send" }).first().click()
      await reads(his, "Ben's answer")
      assert.equal(await hers.locator("[data-pane-key]").getByText(THERE).count(), 0)

      await pick(his, "Hand Back to ana")
      await stands(his, "Handed back to ana")
      assert.equal(await composer(his).count(), 0)
      await composer(hers).waitFor({ timeout: SOON_MS })
      assert.equal(await bar(hers).count(), 0)
      await reads(hers, THERE)
      await reads(hers, "Ben's answer")

      for (const each of windows)
        assert.deepEqual(
          each.errors().filter((error) => !/Git 2\.44 or newer/.test(error)),
          [],
        )
    } finally {
      await Promise.all(accounts.map(({ close }) => close()))
      const { verdict, problems } = await theirs.stop()
      assert.equal(verdict, "pass", problems.join("\n"))
    }
  },
)
