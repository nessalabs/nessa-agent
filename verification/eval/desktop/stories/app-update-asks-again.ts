import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Page } from "playwright"
import type { AgentHandle, PersonClient } from "../../src/api.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { activity, audited } from "../apps.ts"
import { refusal } from "../conversations.ts"
import { answerSetup } from "../pages/apps.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { auditRecords } from "../records/audit.ts"

const APP = "update-notes"
const NAME = "Update notes"
const FILE = `outputs/${APP}.html`
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"

function pageOf(words: string): string {
  return `<!doctype html><title>${NAME}</title><p>${words}</p>`
}

function base64(text: string): string {
  return Buffer.from(text).toString("base64")
}

async function publishPage(
  page: Page,
  client: PersonClient,
  agent: AgentHandle,
  text: string,
  abort: AbortSignal,
): Promise<string> {
  const chatId = await createChatInWindow(
    page,
    client,
    agent,
    `open a chat for ${text}`,
    `ready for ${text}`,
    abort,
  )
  const before = await client.conversation.read(chatId)
  const seen = new Set(before.messages.map((message) => message.executionId))
  await agent.queueTurn({
    steps: [
      { do: "write", path: FILE, text },
      {
        do: "tool",
        title: "publish_file",
        call: {
          server: "nessa-agents",
          tool: "publish_file",
          arguments: { path: FILE },
        },
      },
      { do: "text", chunks: ["Published."] },
      { do: "end" },
    ],
  })
  await chatRow(page, chatId).first().click()
  await page.getByRole("textbox", { name: "Message" }).first().fill("publish the page")
  await page.getByRole("button", { name: "Send" }).first().click()
  await waitFor(
    () => client.conversation.read(chatId),
    (view) =>
      view.messages.some(
        (message) => !seen.has(message.executionId) && message.status === "completed",
      ),
    abort,
    "the publish turn to settle",
  )
  return chatId
}

async function installAsApp(page: Page, chatId: string, abort: AbortSignal) {
  const name = `${APP}.html`
  await chatRow(page, chatId).first().click()
  await page.locator(FOCUSED_PANE).locator("[data-chat-context-button]").click()
  const outputsRow = page
    .locator("[data-chat-details-card] .chat-context-output")
    .filter({ hasText: name })
    .locator(".chat-context-output-open")
  await waitFor(
    () => outputsRow.count(),
    (count) => count > 0,
    abort,
    `the details card to list ${name}`,
  )
  await outputsRow.click()
  const fileRow = page.locator(`[data-outputs-view] [data-output-row="${name}"]`)
  await waitFor(
    () => fileRow.count(),
    (count) => count > 0,
    abort,
    `Outputs to show ${name}`,
  )
  await fileRow.first().click()
  await page.locator('[data-slot="focus-view-menu-trigger"]').click()
  const installItem = page.locator('[data-output-action="installApp"]')
  await waitFor(
    () => installItem.count(),
    (count) => count > 0,
    abort,
    "the Outputs menu to offer Install as app",
  )
  await installItem.click()
}

async function closeOutputs(page: Page, abort: AbortSignal) {
  await page.keyboard.press("Escape")
  await waitFor(
    () => page.locator("[data-outputs-view]").count(),
    (count) => count === 0,
    abort,
    "Escape to close Outputs",
  )
}

export default story(
  {
    rule: "PLUGIN-005",
    scenario: "wider-update-asks-again",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "records.read",
    ],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      records: [auditRecords],
    },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window

    const first = pageOf("first")
    const second = pageOf("second")
    const third = pageOf("third")
    const asked = (await owner.apps.pageStarter(APP, "1.0.0", base64(first))).review
    const left = asked.requestedCapabilities[0]
    assert.ok(left, "the page asks for something the person can leave off")

    const firstChat = await publishPage(page, client, agent, first, abort)
    await installAsApp(page, firstChat, abort)
    const setUp = page.locator(`[data-setup-sheet="${APP}"][data-setup-purpose="setup"]`)
    await setUp.waitFor()
    await setUp.locator(`[data-setup-ask="${left}"] [role="switch"]`).click()
    const firstDigest = await answerSetup(page, abort, APP, true)
    await closeOutputs(page, abort)
    await waitFor(
      () => activity(owner, APP),
      (app) => app?.digest === firstDigest,
      abort,
      "the first version to be installed",
    )

    const secondChat = await publishPage(page, client, agent, second, abort)
    await installAsApp(page, secondChat, abort)
    const update = page.locator(
      `[data-setup-sheet="${APP}"][data-setup-purpose="update"]`,
    )
    await update.waitFor()
    assert.equal(
      await update.locator('[data-slot="dialog-title"]').innerText(),
      `Update ${NAME}`,
      "the sheet says it updates the app",
    )
    assert.equal(
      await update.locator("[data-setup-accept]").innerText(),
      "Update",
      "the sheet is answered with Update",
    )
    assert.equal(
      await update.locator("[data-setup-trust]").getAttribute("data-setup-trust"),
      "local",
      "a version the team did not approve carries its trust tag",
    )
    assert.equal(
      await update
        .locator(`[data-setup-ask="${left}"] [role="switch"]`)
        .getAttribute("aria-checked"),
      "false",
      "what the person left off opens off",
    )
    const secondDigest = await update.getAttribute("data-setup-digest")
    assert.ok(
      secondDigest && secondDigest !== firstDigest,
      "the sheet names the new version",
    )
    assert.equal(
      (await activity(owner, APP))?.digest,
      firstDigest,
      "nothing is installed until the person answers",
    )
    assert.ok(await audited(world, APP, "app_update", "asked"))

    await answerSetup(page, abort, APP, true)
    await closeOutputs(page, abort)
    await waitFor(
      () => activity(owner, APP),
      (app) => app?.digest === secondDigest,
      abort,
      "the person's Update to install the new version",
    )
    assert.ok(await audited(world, APP, "app_update", "updated"))
    const issued = await owner.apps.issueCredential(APP, randomUUID())
    assert.ok(
      !issued.capabilities.includes(left),
      "what the person left off stays off after the update",
    )

    const { package: made, review: local } = await owner.apps.pageStarter(
      APP,
      "1.0.0",
      base64(third),
    )
    assert.equal(
      await refusal(
        owner.apps.approveVersion(
          APP,
          local.digest,
          { approved: true, package: made },
          randomUUID(),
        ),
      ),
      "app_source_missing",
      "the team can't vouch for a local app's version",
    )
    const thirdChat = await publishPage(page, client, agent, third, abort)
    await installAsApp(page, thirdChat, abort)
    const thirdSheet = page.locator(
      `[data-setup-sheet="${APP}"][data-setup-purpose="update"]`,
    )
    await thirdSheet.waitFor({ state: "visible" })
    assert.equal(
      await thirdSheet.getAttribute("data-setup-digest"),
      local.digest,
      "a local app's update always asks again",
    )
    assert.equal(
      (await activity(owner, APP))?.digest,
      secondDigest,
      "nothing is installed until the person answers",
    )
    await answerSetup(page, abort, APP, true)
    await waitFor(
      () => activity(owner, APP),
      (app) => app?.digest === local.digest,
      abort,
      "the person's Update to install the third version",
    )
    await closeOutputs(page, abort)
    assert.deepEqual(window.errors(), [])
  },
)
