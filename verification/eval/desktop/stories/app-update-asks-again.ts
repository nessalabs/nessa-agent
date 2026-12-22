import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Page } from "playwright"
import type { AgentHandle, PersonClient } from "../../src/api.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { activity, audited } from "../apps.ts"
import { answerSetup } from "../pages/apps.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { auditRecords } from "../records/audit.ts"

const APP = "update-notes"
const NAME = "Update notes"
const ASKING = "asking-notes"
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
  words: string,
  abort: AbortSignal,
): Promise<string> {
  const chatId = await createChatInWindow(
    page,
    client,
    agent,
    `open a chat for ${words}`,
    `ready for the ${words} page`,
    abort,
  )
  const before = await client.conversation.read(chatId)
  const seen = new Set(before.messages.map((message) => message.executionId))
  await agent.queueTurn({
    steps: [
      { do: "write", path: FILE, text: pageOf(words) },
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

async function askingPackage(owner: PersonClient, version: string) {
  const { package: made } = await owner.apps.starter(ASKING, version)
  const manifest = JSON.parse(Buffer.from(made.manifest, "base64").toString()) as Record<
    string,
    unknown
  >
  return {
    ...made,
    manifest: base64(
      JSON.stringify({ ...manifest, requestedCapabilities: ["list", "create"] }),
    ),
  }
}

async function leftOffStaysOff(owner: PersonClient) {
  const installed = await askingPackage(owner, "1.0.0")
  const review = await owner.apps.review(installed)
  await owner.apps.install(installed, review.digest, randomUUID(), {
    turnedOff: ["create"],
  })
  const next = await askingPackage(owner, "1.1.0")
  const asked = await owner.apps.update(next, randomUUID())
  assert.ok(asked.kind === "asked", "a local app's update asks the person")
  assert.deepEqual(asked.turnedOff, ["create"], "what the person left off opens off")
  await owner.apps.update(next, randomUUID(), {
    reviewedDigest: asked.review.digest,
    turnedOff: asked.turnedOff,
  })
  const issued = await owner.apps.issueCredential(ASKING, randomUUID())
  assert.deepEqual(
    issued.capabilities,
    ["list"],
    "what the person left off stays off after the update",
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

    const firstChat = await publishPage(page, client, agent, "first", abort)
    await installAsApp(page, firstChat, abort)
    const setUp = page.locator(`[data-setup-sheet="${APP}"][data-setup-purpose="setup"]`)
    await setUp.waitFor()
    const firstDigest = await answerSetup(page, abort, APP, true)
    await closeOutputs(page, abort)
    await waitFor(
      () => activity(owner, APP),
      (app) => app?.digest === firstDigest,
      abort,
      "the first version to be installed",
    )

    const secondChat = await publishPage(page, client, agent, "second", abort)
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
    const { package: approved, review: vouched } = await owner.apps.pageStarter(
      APP,
      "1.0.0",
      base64(pageOf("third")),
    )
    await owner.apps.approveVersion(
      APP,
      vouched.digest,
      { approved: true, package: approved },
      randomUUID(),
    )
    const thirdChat = await publishPage(page, client, agent, "third", abort)
    await installAsApp(page, thirdChat, abort)
    const thirdSheet = page.locator(
      `[data-setup-sheet="${APP}"][data-setup-purpose="update"]`,
    )
    await thirdSheet.waitFor({ state: "visible" })
    assert.equal(
      await thirdSheet.getAttribute("data-setup-digest"),
      vouched.digest,
      "a local app's update asks again even when the team approved that version",
    )
    assert.equal(
      (await activity(owner, APP))?.digest,
      secondDigest,
      "nothing is installed until the person answers",
    )
    await answerSetup(page, abort, APP, true)
    await waitFor(
      () => activity(owner, APP),
      (app) => app?.digest === vouched.digest,
      abort,
      "the person's Update to install the approved version",
    )
    await closeOutputs(page, abort)
    assert.deepEqual(window.errors(), [])

    await leftOffStaysOff(owner)
  },
)
