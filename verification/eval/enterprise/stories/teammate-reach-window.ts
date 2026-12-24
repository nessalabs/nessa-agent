import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import { join } from "node:path"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  nessaClient,
  person,
  story,
  waitFor,
  waitForDirectorySync,
  type PersonClient,
} from "../../src/index.ts"
import { repoRoot } from "../../src/capabilities.ts"
import { freePort, gatewayExecutable } from "../../src/gateway-env.ts"
import { realTimer } from "../../src/time.ts"
import { defaultModelOf } from "../group-turns.ts"
import {
  linkGatewayToOrg,
  startHostedOrgGateway,
  startOrgRelay,
  startPersonalGateway,
  writeNativeConfig,
  type OrgRelay,
  type PersonalGateway,
} from "../guest-topology.ts"
import {
  desktopSignInToOrg,
  forgetOrganizationGateway,
  showTasksView,
  signInHostedSession,
  type HostedSession,
} from "../hosted-window.ts"
import { lookAgain } from "../share-window.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const ORGANIZATION = "Acme Robotics"
const OWNER_MAC = "Saurav's Mac"
const REACH_MS = 90_000
const UI_TIMEOUT_MS = 30_000

const TINY_PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
  "base64",
)

async function holdImage(client: PersonClient, conversationId: string) {
  const { asImageAttachment } = await nessaClient()
  const file = {
    digest: `sha256:${createHash("sha256").update(TINY_PNG).digest("hex")}`,
    mimeType: "image/png",
    size: TINY_PNG.length,
  }
  const { ticket } = await client.calls.sessions.beginAttachmentUpload({
    conversationId,
    ...file,
  })
  assert.ok(ticket, "a chat that holds nothing yet asks for the bytes")
  const stored = await client.files.upload({
    ticket,
    mimeType: "image/png",
    bytes: new Blob([TINY_PNG], { type: "image/png" }),
  })
  const image = asImageAttachment(stored)
  assert.ok(image, `gateway stored image attachment as ${stored.mimeType}`)
  return image
}

export default story(
  {
    rule: "GUEST-007",
    scenario: "teammate-reach-bridge-window",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "agent.mock.claude",
    ],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
      agents: { claude: mock.claude() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    assert.ok(world.gateway, "world has a gateway")
    writeNativeConfig(world.gateway.namespace, "127.0.0.1:0")
    await world.server.restart()
    const gatewayBin = gatewayExecutable(undefined, process.env, repoRoot)
    const localClient = await people.owner.app()
    const wallNow = () => world.clock.wallNow()
    const relayAddress = `127.0.0.1:${await freePort()}`

    const org = await startHostedOrgGateway(
      {
        executable: gatewayBin,
        instance: `eval-teammate-reach-${seed}`,
        environment: {
          NESSA_ORGANIZATION_NAME: ORGANIZATION,
          NESSA_ORGANIZATION_RELAY: relayAddress,
        },
      },
      abort,
    )
    let ownerSession: HostedSession | undefined
    let teammateSession: HostedSession | undefined
    let relay: OrgRelay | undefined
    let personal: PersonalGateway | undefined

    try {
      org.idp.member("user_owner")
      await waitForDirectorySync(org.idp, realTimer())

      const ownerWindow = await people.owner.window(undefined, { host: "desktop" })
      try {
        const page = ownerWindow.page
        await advancedMode(page, abort)
        await closeSettings(page, abort)
        await desktopSignInToOrg(
          page,
          org.url,
          org.idp,
          { user: "user_teammate", keep: true },
          abort,
        )

        ownerSession = await signInHostedSession(
          org.url,
          "user_owner",
          wallNow,
          "eval-tr",
        )
        const keys = await ownerSession.client.calls.organization.listKeys()
        relay = await startOrgRelay(
          gatewayBin,
          { PATH: process.env.PATH ?? "" },
          keys,
          abort,
          relayAddress,
        )
        teammateSession = await signInHostedSession(
          org.url,
          "user_teammate",
          wallNow,
          "eval-tr",
        )
        const teammateId = teammateSession.client.productSession!.principalId!
        const ownerId = ownerSession.client.productSession!.principalId!

        await linkGatewayToOrg(
          localClient,
          teammateSession.client,
          teammateId,
          keys,
          relayAddress,
        )
        personal = await startPersonalGateway(
          {
            executable: gatewayBin,
            instance: `tr-personal-${seed}`,
            configPath: world.gateway
              ? join(world.gateway.namespace, "config.json")
              : undefined,
          },
          abort,
        )
        const { gatewayKey } = await linkGatewayToOrg(
          personal.client,
          ownerSession.client,
          ownerId,
          keys,
          relayAddress,
        )

        const chatId = randomUUID()
        const said = `teammate-reach hello ${seed}`
        await newChat(personal.client, {
          conversationId: chatId,
          agent: agents.claude.kind,
        })
        const image = await holdImage(personal.client, chatId)
        await agents.claude.queueTurn({
          steps: [
            { do: "text", chunks: [`teammate-reach reply ${seed}`] },
            { do: "end" },
          ],
        })
        await sendText(personal.client, chatId, said, { attachments: [image] })
        await waitFor(
          async () =>
            (await personal!.client.calls.sessions.get({ conversationId: chatId }))
              .messages.length > 0,
          (answered) => answered,
          AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
          "colleague chat to answer",
        )

        const subject = {
          kind: "person" as const,
          id: teammateId,
          organizationId: keys.organizationId,
        }
        const requestId = (what: string) => `tr-${seed}-${what}`
        await personal.client.calls.sharing.setShare(
          { resource: { kind: "conversation", id: chatId }, subject, access: "comment" },
          { requestId: requestId("comment") },
        )
        await ownerSession.client.calls.sharing.createShareOffer(
          { gatewayKey, subject: { kind: "person", id: teammateId }, title: OWNER_MAC },
          { requestId: requestId("offer") },
        )

        const entry = page.locator(".shared-with-you-entry")
        const list = page.locator("[data-shared-with-you]")
        const row = page.locator(
          `[data-shared-gateway][data-shared-row="conversation:${chatId}"]`,
        )
        let lastLookAt = 0
        const showList = async () => {
          const now = wallNow()
          if (now - lastLookAt >= 5_000) {
            lastLookAt = now
            await lookAgain(page)
          }
          if (!(await list.isVisible()) && (await entry.count()) > 0)
            await entry.click().catch(() => {})
        }

        await showTasksView(page)
        await waitFor(
          async () => {
            await showList()
            return (await row.count()) > 0
          },
          (listed) => listed,
          AbortSignal.any([abort, AbortSignal.timeout(REACH_MS)]),
          "colleague shared chat to appear under Shared with you",
        )
        const detail = (await row.textContent()) ?? ""
        assert.ok(detail.includes(OWNER_MAC))
        assert.ok(detail.includes("Can comment"))

        const chat = page.locator(
          '[data-pane-key][data-pane-focused] .workspace-conversation[data-viewer="comment"]',
        )
        await row.click()
        await waitFor(
          async () =>
            (await chat.count()) > 0 && ((await chat.textContent()) ?? "").includes(said),
          (opened) => opened,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "colleague chat to open over bridge",
        )

        const picture = chat
          .locator('.workspace-message[data-role="user"]')
          .filter({ hasText: said })
          .locator('ul[aria-label="1 attachment"] img')
        await waitFor(
          async () =>
            (await picture.count()) === 1 &&
            (await picture.evaluate(
              (img: HTMLImageElement) => img.complete && img.naturalWidth > 0,
            )),
          (painted) => painted,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "attachment image to render over bridge",
        )

        const remark = `teammate remark ${seed}`
        await chat.locator("textarea").fill(remark)
        await chat.getByRole("button", { name: "Send", exact: true }).click({
          timeout: 10_000,
        })
        await waitFor(
          async () => {
            const view = await personal!.client.calls.sessions.get({
              conversationId: chatId,
            })
            return view.notes.some((note) => note.text === remark)
          },
          (kept) => kept,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "teammate comment to persist on colleague gateway",
        )

        const away = chat.locator("[data-shared-away]")
        personal.client.close()
        await personal.restart(async () => {
          await waitFor(
            async () => (await away.count()) > 0,
            (shown) => shown,
            AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
            "chat to show away while colleague gateway is stopped",
          )
          assert.ok(((await away.textContent()) ?? "").includes(`${OWNER_MAC} is away`))
        }, abort)
        await waitFor(
          async () =>
            (await away.count()) === 0 && (await chat.locator("textarea").count()) > 0,
          (back) => back,
          AbortSignal.any([abort, AbortSignal.timeout(REACH_MS)]),
          "chat to recover when colleague gateway returns",
        )

        const model = await defaultModelOf(localClient, agents.claude)
        const madeProject = (
          await personal.client.calls.projects.create(
            {
              name: `Reached project ${seed}`,
              agent: agents.claude.kind,
              model,
              coordinator: false,
            },
            { requestId: requestId("project") },
          )
        ).channel
        const channelId = madeProject.channelId

        const projectSaid: string[] = []
        const chatIn = async (label: string, inProject: boolean) => {
          const conversationId = randomUUID()
          await newChat(personal!.client, {
            conversationId,
            agent: agents.claude.kind,
            ...(inProject ? { channelId } : {}),
          })
          const text = `teammate-reach ${label} ${seed}`
          await agents.claude.queueTurn({
            steps: [{ do: "text", chunks: [`reply ${label} ${seed}`] }, { do: "end" }],
          })
          await sendText(personal!.client, conversationId, text)
          await waitFor(
            async () =>
              (await personal!.client.calls.sessions.get({ conversationId })).messages
                .length > 0,
            (done) => done,
            AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
            `colleague ${label} chat to answer`,
          )
          return { conversationId, text }
        }
        for (const label of ["first", "second"]) {
          const created = await chatIn(label, true)
          projectSaid.push(created.text)
        }
        const outside = await chatIn("outside", false)
        const { issueId } = (
          await personal.client.calls.issues.create({
            projectId: channelId,
            title: `Reached task ${seed}`,
            description: "What should be true: a teammate reads it over the bridge.",
          })
        ).issue
        await personal.client.calls.sharing.setShare(
          { resource: { kind: "channel", id: channelId }, subject, access: "read" },
          { requestId: requestId("project-read") },
        )
        await personal.client.calls.sharing.setShare(
          { resource: { kind: "issue", id: issueId }, subject, access: "comment" },
          { requestId: requestId("issue-comment") },
        )

        const projectRow = page.locator(
          `[data-shared-gateway][data-shared-row="channel:${channelId}"]`,
        )
        const issueRow = page.locator(
          `[data-shared-gateway][data-shared-row="issue:${issueId}"]`,
        )
        await waitFor(
          async () => {
            await showList()
            return (await projectRow.count()) > 0 && (await issueRow.count()) > 0
          },
          (listed) => listed,
          AbortSignal.any([abort, AbortSignal.timeout(REACH_MS)]),
          "colleague project and issue to appear under Shared with you",
        )
        assert.ok(((await projectRow.textContent()) ?? "").includes("Can read"))
        assert.ok(((await issueRow.textContent()) ?? "").includes("Can comment"))

        await issueRow.click()
        const issueView = page.locator(
          `[data-shared-issue="${issueId}"][data-access="comment"] .issue-detail`,
        )
        await issueView.waitFor({ timeout: UI_TIMEOUT_MS })
        const issueRemark = `bridge issue comment ${seed}`
        await issueView
          .locator('textarea[aria-label="Leave a comment"]')
          .fill(issueRemark)
        await issueView.getByRole("button", { name: "Comment", exact: true }).click({
          timeout: 10_000,
        })
        await waitFor(
          async () => {
            const read = await personal!.client.calls.issues.get({ issue: issueId })
            return read.entries.some((entry) => entry.body === issueRemark)
          },
          (landed) => landed,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "bridge issue comment to persist on colleague board",
        )

        await showList()
        await projectRow.click()
        const projectView = page.locator(
          `[data-shared-project="${channelId}"][data-shared-gateway]`,
        )
        const projectRows = projectView.locator("[data-chat]")
        await waitFor(
          async () => (await projectRows.count()) === 2,
          (both) => both,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "shared project to list exactly its 2 chats",
        )
        const chatIds = await projectRows.evaluateAll((nodes) =>
          nodes.map((node) => (node as HTMLElement).dataset.chat ?? ""),
        )
        assert.equal(
          chatIds.some((id) => id.includes(outside.conversationId)),
          false,
          "outside chat is not listed in shared project",
        )

        await projectView.locator('[data-tab="tasks"]').click()
        await projectView.locator(`[id="issue-row-${issueId}"]`).waitFor({
          timeout: UI_TIMEOUT_MS,
        })

        await projectView.locator('[data-tab="chats"]').click()
        await projectView
          .locator(`[data-chat="${chatIds[0]}"]`)
          .click({ timeout: 15_000 })
        const reading = page.locator(
          '[data-pane-key][data-pane-focused] .workspace-conversation[data-viewer="read"]',
        )
        await waitFor(
          async () => {
            if ((await reading.count()) === 0) return false
            const text = (await reading.textContent()) ?? ""
            return projectSaid.some((entry) => text.includes(entry))
          },
          (opened) => opened,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "project chat to open read-only over bridge",
        )

        await showList()
        await projectRow.click()

        await personal.client.calls.organization.unlink()
        await waitFor(
          async () =>
            (await page.locator(".shared-ended[data-shared-ended]").count()) > 0 ||
            (await projectView.count()) === 0,
          (ended) => ended,
          AbortSignal.any([abort, AbortSignal.timeout(REACH_MS)]),
          "open project to end when colleague gateway unlinks",
        )
        await waitFor(
          async () => {
            await showList()
            return (await page.locator("[data-shared-gateway]").count()) === 0
          },
          (gone) => gone,
          AbortSignal.any([abort, AbortSignal.timeout(REACH_MS)]),
          "Shared with you to clear all colleague rows after unlink",
        )
        await showTasksView(page)
      } finally {
        try {
          await localClient.calls.organization.unlink().catch(() => {})
          await forgetOrganizationGateway(ownerWindow.page, org.url, abort)
        } finally {
          await ownerWindow.close()
        }
      }
    } finally {
      await personal?.close().catch(() => {})
      await relay?.close().catch(() => {})
      for (const session of [teammateSession, ownerSession]) {
        try {
          session?.client.close()
        } catch (error) {
          void error
        }
      }
      await org.close()
    }
  },
)
