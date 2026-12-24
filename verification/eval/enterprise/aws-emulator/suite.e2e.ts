import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { after, before, describe, it } from "node:test"
import type { Page } from "playwright"
import hostedReturnDefaults from "../../../../protocol/defaults/hosted-sign-in-return.json" with { type: "json" }
import { nessaClient } from "../../src/index.ts"
import { realTimer } from "../../src/time.ts"
import { waitFor } from "../../src/wait.ts"
import { advancedMode, closeSettings } from "../../src/window-settings.ts"
import { refusalCode } from "../group-turns.ts"
import {
  changeShareFromWindow,
  openSharedChat,
  shareFromWindow,
} from "../share-window.ts"
import {
  DEFAULT_SANDBOX_IMAGE,
  openAwsEmulator,
  type AwsEmulatorHandle,
} from "./harness.ts"
import { decodeEc2UserData, parseXmlTag } from "./protocol.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const UI_TIMEOUT_MS = 30_000

const SMOKE_MODEL_TURN = {
  steps: [
    { do: "model", stream: true, save: "smoke" },
    { do: "credential", save: "token" },
    {
      do: "text",
      chunks: [
        "Egress smoke answered: ",
        "status=${smoke.status} provider=${smoke.responseId} token=${token}",
      ],
    },
    { do: "end" },
  ],
}

async function sendInFocusedPane(page: Page, text: string): Promise<void> {
  const pane = page.locator("[data-pane-key][data-pane-focused]")
  const field = pane.locator("textarea").first()
  await field.waitFor({ timeout: UI_TIMEOUT_MS })
  await field.fill(text)
  await pane.getByRole("button", { name: "Send", exact: true }).click({
    timeout: 15_000,
  })
}

describe("AWS emulator end-to-end", () => {
  let aws: AwsEmulatorHandle
  const runTag = randomUUID().slice(0, 8)

  before(async () => {
    aws = await openAwsEmulator()
  })

  after(async () => {
    await aws?.close()
  })

  it("teams sharing, role permissions, and member removal on emulated RDS, KMS, and Cognito", async () => {
    const abort = AbortSignal.timeout(180_000)
    await aws.withGateway(
      {
        mode: "rds",
        agents: ["claude"],
        window: true,
      },
      async (gw) => {
        const mockClaude = gw.agents.claude
        assert.ok(mockClaude, "mock claude agent configured")

        const { HostedSignIn, HOSTED_REDIRECT_REFUSED_MESSAGE } = await nessaClient()
        const signIn = await HostedSignIn.forGateway(gw.url, {
          now: () => realTimer().now(),
        })
        assert.ok(signIn, "hosted gateway exposes sign-in discovery")
        const documentedReturn = `http://${hostedReturnDefaults.loopbackHost}:${hostedReturnDefaults.loopbackPort}${hostedReturnDefaults.callbackPath}`
        await signIn.verifyRedirect(documentedReturn)
        const refusedReturn = `http://${hostedReturnDefaults.loopbackHost}:${hostedReturnDefaults.loopbackPort + 1}${hostedReturnDefaults.callbackPath}`
        await assert.rejects(
          () => signIn.verifyRedirect(refusedReturn),
          (error: unknown) =>
            typeof error === "object" &&
            error !== null &&
            (error as { code?: unknown }).code === "redirect_refused" &&
            (error as { message?: unknown }).message === HOSTED_REDIRECT_REFUSED_MESSAGE,
        )

        const admin = await gw.signInAdmin()
        for (const method of [
          "org.keys",
          "org.attestGateway",
          "org.attestSession",
          "share.offer",
          "share.offerRevoke",
          "share.offers",
        ]) {
          assert.ok(
            !admin.client.productSession.methods.includes(method),
            `stack-deployed gateway without org attestation omits ${method} from ready methods`,
          )
        }
        const bob = await gw.inviteAndSignIn(admin, `bob-${runTag}@nessa.test`, {
          role: "member",
          displayName: "Bob",
        })
        const carol = await gw.inviteAndSignIn(admin, `carol-${runTag}@nessa.test`, {
          role: "member",
          displayName: "Carol",
        })

        await gw.createTeamProject(admin, {
          name: "Platform Team",
          members: [admin, bob, carol],
          agent: mockClaude,
          projectName: "Launchpad",
          account: "platform-team",
        })

        const adminWindow = await admin.window()
        try {
          const bobWindow = await bob.window()
          try {
            const adminPage = adminWindow.page
            const bobPage = bobWindow.page
            await advancedMode(adminPage, abort)
            await closeSettings(adminPage, abort)
            await advancedMode(bobPage, abort)
            await closeSettings(bobPage, abort)

            const openingPrompt = `Draft the launch checklist ${runTag}`
            await mockClaude.queueTurn({
              steps: [
                { do: "text", chunks: ["Checklist drafted for team review."] },
                { do: "end" },
              ],
            })
            await adminPage.keyboard.press("ControlOrMeta+KeyN")
            const home = adminPage.locator(
              "[data-pane-key][data-pane-focused] .workspace-pane-home",
            )
            const homeField = home.locator("textarea")
            await homeField.waitFor({ timeout: UI_TIMEOUT_MS })
            await homeField.fill(openingPrompt)
            await home.getByRole("button", { name: "Send", exact: true }).click({
              timeout: 15_000,
            })

            const chatId = await waitFor(
              async () => {
                const listed = await admin.client.calls.sessions.list()
                for (const row of listed.conversations) {
                  const view = await admin.client.calls.sessions.get({
                    conversationId: row.conversationId,
                  })
                  if (view.messages.some((msg) => msg.userText === openingPrompt)) {
                    return row.conversationId
                  }
                }
                return null
              },
              (id): id is string => typeof id === "string",
              AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
              "window composer turn to create a conversation",
            )
            assert.ok(chatId)
            assert.equal(await gw.settle(admin, chatId, openingPrompt), "completed")

            const resource = { kind: "conversation" as const, id: chatId }
            const bobKey = `person:${bob.principalId}`
            const carolKey = `person:${carol.principalId}`

            const bobBeforeShare = await bob.client.calls.sessions.list()
            assert.ok(
              !bobBeforeShare.conversations.some(
                (each) => each.conversationId === chatId,
              ),
              "unshared chat is hidden from bob",
            )
            assert.equal(
              await refusalCode(
                bob.client.calls.sessions.get({ conversationId: chatId }),
              ),
              "conversation_not_found",
              "bob cannot read an unshared chat",
            )

            await shareFromWindow(adminPage, chatId, bob.principalId, "read", abort)
            const readShare = (
              await admin.client.calls.sharing.listShares({ resource })
            ).shares.find(
              (each) =>
                each.subject.kind === "person" && each.subject.id === bob.principalId,
            )
            assert.equal(readShare?.access, "read")
            assert.ok(
              readShare?.revision !== undefined && readShare.revision > 0,
              "read share created with positive revision",
            )

            const reading = await openSharedChat(bobPage, chatId, "read", abort)
            assert.equal(
              await reading.locator("[data-shared-read-only]").isVisible(),
              true,
              "read share renders read-only banner",
            )
            assert.equal(
              await reading.locator("textarea").count(),
              0,
              "read share renders no composer",
            )
            await waitFor(
              async () =>
                ((await bobPage.textContent("body")) ?? "").includes(openingPrompt),
              (shown) => shown,
              AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
              "opening prompt to appear in bob's read-only window",
            )
            assert.equal(
              await refusalCode(
                bob.client.calls.sessions.addNote(
                  {
                    conversationId: chatId,
                    text: "Viewers should not be able to comment",
                    delivery: "record_only",
                  },
                  { requestId: `comment-denied-${randomUUID()}` },
                ),
              ),
              "forbidden",
              "reader cannot comment",
            )
            assert.equal(
              await refusalCode(
                sendText(bob.client, chatId, "Readers cannot send turns"),
              ),
              "forbidden",
              "reader cannot submit turns",
            )

            await changeShareFromWindow(adminPage, chatId, bobKey, "comment", abort)
            const commentShare = (
              await admin.client.calls.sharing.listShares({ resource })
            ).shares.find(
              (each) =>
                each.subject.kind === "person" && each.subject.id === bob.principalId,
            )
            assert.equal(commentShare?.access, "comment")
            assert.ok(
              commentShare?.revision !== undefined &&
                commentShare.revision > readShare.revision,
              "comment share advances share revision",
            )

            const commenting = await openSharedChat(bobPage, chatId, "comment", abort)
            const commentText = `Looks good from Bob ${runTag}`
            await commenting.locator("textarea").fill(commentText)
            await commenting.getByRole("button", { name: "Send", exact: true }).click({
              timeout: 15_000,
            })

            for (const [page, label] of [
              [adminPage, "Bob"],
              [bobPage, "You"],
            ] as const) {
              await waitFor(
                async () =>
                  page
                    .locator("[data-note-comment]")
                    .filter({ hasText: `${label} commented: ${commentText}` })
                    .first()
                    .isVisible(),
                (shown) => shown,
                AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
                `comment to appear labeled "${label} commented:"`,
              )
            }
            const adminCandidate = (
              await bob.client.calls.sharing.getShareCandidates()
            ).people.find((person) => person.principalId === admin.principalId)
            assert.ok(adminCandidate, "bob sees admin in share.candidates")
            const expectedOwner = adminCandidate.displayName?.trim() || "the owner"
            await waitFor(
              async () =>
                bobPage
                  .locator("[data-shared-comment-only]")
                  .filter({
                    hasText: `You can comment on this chat but not send to it. Ask ${expectedOwner} for use access.`,
                  })
                  .first()
                  .isVisible(),
              (shown) => shown,
              AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
              `comment-only note with owner name (${expectedOwner}) to show above composer before typing`,
            )
            const afterComment = await admin.client.calls.sessions.get({
              conversationId: chatId,
            })
            assert.ok(
              afterComment.notes.some((each) => each.text === commentText),
              "admin sees bob's persisted comment note",
            )
            let commentOnlyRefusal: unknown
            try {
              await sendText(bob.client, chatId, "Commenters cannot send turns")
            } catch (error) {
              commentOnlyRefusal = error
            }
            assert.equal(
              await refusalCode(Promise.reject(commentOnlyRefusal)),
              "share_comment_only",
              "commenter cannot submit turns",
            )
            assert.equal(
              commentOnlyRefusal instanceof Error ? commentOnlyRefusal.message : "",
              "You can comment on this chat but not send to it. Ask the owner for use access.",
              "comment-only refusal carries specific message instead of generic fallback",
            )

            await changeShareFromWindow(adminPage, chatId, bobKey, "use", abort)
            const useShare = (
              await admin.client.calls.sharing.listShares({ resource })
            ).shares.find(
              (each) =>
                each.subject.kind === "person" && each.subject.id === bob.principalId,
            )
            assert.equal(useShare?.access, "use")
            assert.ok(
              useShare?.revision !== undefined &&
                useShare.revision > commentShare.revision,
              "use share advances share revision",
            )

            const using = await openSharedChat(bobPage, chatId, "use", abort)
            const followUpPrompt = `Bob follow-up question ${runTag}`
            await mockClaude.queueTurn({
              steps: [
                { do: "text", chunks: ["Answered Bob's follow-up in the shared chat."] },
                { do: "end" },
              ],
            })
            await using.locator("textarea").fill(followUpPrompt)
            await using.getByRole("button", { name: "Send", exact: true }).click({
              timeout: 15_000,
            })
            assert.equal(await gw.settle(bob, chatId, followUpPrompt), "completed")
            const transcript = await admin.client.calls.sessions.get({
              conversationId: chatId,
            })
            assert.ok(
              transcript.messages.some((each) => each.userText === followUpPrompt),
              "admin sees bob's shared turn submitted from the window",
            )

            await shareFromWindow(adminPage, chatId, carol.principalId, "read", abort)
            assert.equal(
              (await carol.client.calls.sessions.get({ conversationId: chatId }))
                .conversationId,
              chatId,
              "carol can read chat with read grant",
            )
            await changeShareFromWindow(adminPage, chatId, carolKey, "remove", abort)
            assert.equal(
              await refusalCode(
                carol.client.calls.sessions.get({ conversationId: chatId }),
              ),
              "conversation_not_found",
              "carol loses read access after share removal",
            )

            assert.deepEqual(
              bobWindow.errors(),
              [],
              "bob window ran without console or page errors",
            )
            assert.deepEqual(
              adminWindow.errors(),
              [],
              "admin window ran without console or page errors",
            )

            const bobClose = bob.waitClose(20_000)
            await admin.client.calls.organization.removePerson({
              principalId: bob.principalId,
            })
            const closed = await bobClose
            assert.ok(
              closed.code !== undefined || closed.reason !== undefined,
              "bob's socket closed with close status after person.remove",
            )
            await assert.rejects(
              () => gw.connectWithToken(bob.token, "bob-reconnect-after-remove"),
              "removed member cannot reconnect with prior Cognito token",
            )
          } finally {
            await bobWindow.close()
          }
        } finally {
          await adminWindow.close()
        }
        await admin.close()
        await carol.close()
      },
    )
  })

  it("S3 snapshot bucket, EC2 sandbox launch template, and EC2-composed gateway run against the deployed stack", async () => {
    const bucket = aws.outputs.get("BlobBucketName") ?? ""
    const prefix = aws.outputs.get("BlobPrefix") ?? ""
    assert.ok(bucket, "BlobBucketName stack output is present")
    const probeKey = `${prefix}sandbox-snapshots/emulator-probe.txt`
    const payload = `snapshot-probe-${randomUUID()}`

    await aws.awsS3("PUT", `/${bucket}/${probeKey}`, payload)
    const fetched = await aws.awsS3("GET", `/${bucket}/${probeKey}`)
    assert.equal(fetched, payload, "S3 snapshot bucket round-trips payload")
    await aws.awsS3("DELETE", `/${bucket}/${probeKey}`)

    const gatewayInstanceId = aws.outputs.get("GatewayInstanceId") ?? ""
    assert.ok(gatewayInstanceId, "GatewayInstanceId stack output is present")
    const userDataXml = await aws.awsQuery("ec2", {
      Action: "DescribeInstanceAttribute",
      Version: "2016-11-15",
      InstanceId: gatewayInstanceId,
      Attribute: "userData",
    })
    const rawUserData = parseXmlTag(userDataXml, "value")
    assert.ok(rawUserData, "gateway EC2 instance returned userData")
    const decoded = decodeEc2UserData(rawUserData)
    assert.ok(
      decoded.includes("#!/bin/sh") || decoded.includes("#!/bin/bash"),
      "decoded gateway userData is a shell boot script",
    )
    assert.ok(
      decoded.includes("nessa deployment check"),
      "decoded gateway boot script runs nessa deployment check",
    )

    const ltId = aws.outputs.get("SandboxLaunchTemplateId") ?? ""
    const ltVersion = aws.outputs.get("SandboxLaunchTemplateVersion") ?? "1"
    const subnetId = (aws.outputs.get("PrivateSubnetIds") ?? "").split(",")[0] ?? ""
    assert.ok(subnetId, "PrivateSubnetIds stack output contains a subnet")
    const runXml = await aws.awsQuery("ec2", {
      Action: "RunInstances",
      Version: "2016-11-15",
      ImageId: "ami-12345678",
      InstanceType: "t4g.small",
      SubnetId: subnetId,
      "LaunchTemplate.LaunchTemplateId": ltId,
      "LaunchTemplate.Version": ltVersion,
      MinCount: "1",
      MaxCount: "1",
    })
    const instanceId = parseXmlTag(runXml, "instanceId")
    assert.ok(instanceId, "EC2 RunInstances returned an instanceId")
    await aws.awsQuery("ec2", {
      Action: "TerminateInstances",
      Version: "2016-11-15",
      "InstanceId.1": instanceId,
    })

    await aws.withGateway(
      {
        mode: "rds",
        sandboxImage: DEFAULT_SANDBOX_IMAGE,
      },
      async (gw) => {
        const admin = await gw.signInAdmin()
        const session = await admin.client.calls.connection.get()
        assert.equal(session.principalId, admin.principalId)
        await admin.close()
      },
    )
  })

  it("team budgets, egress proxy attribution, and usage ledger with Floci Cognito", async () => {
    const abort = AbortSignal.timeout(180_000)
    await aws.withGateway(
      {
        mode: "local-ledger",
        agents: ["codex"],
        window: true,
      },
      async (gw) => {
        const mockCodex = gw.agents.codex
        assert.ok(mockCodex, "mock codex agent configured")

        const admin = await gw.signInAdmin()
        const dave = await gw.inviteAndSignIn(admin, `dave-${runTag}@nessa.test`, {
          role: "member",
          displayName: "Dave",
        })
        const projectName = `Budget Lab ${runTag}`
        const project = await gw.createTeamProject(admin, {
          name: "Budget Team",
          members: [admin, dave],
          agent: mockCodex,
          projectName,
          account: "platform-team-egress",
        })

        const chat = await newChat(admin.client, {
          requestId: `budget-chat-${randomUUID()}`,
          channelId: project.channelId,
          agent: "codex",
          model: project.model,
        })
        const chatId = chat.conversationId
        await admin.client.calls.sessions.setProfile({
          conversationId: chatId,
          profileId: project.profileId,
        })
        await gw.reply(
          admin,
          mockCodex,
          chatId,
          `Budget lab open ${runTag}`,
          `Budget lab ready ${runTag}`,
        )
        const teamScope = { kind: "team" as const, id: project.groupId }

        const initialBudgets = await admin.client.calls.account.listBudgets()
        const tightBudget = await admin.client.calls.account.setBudget(
          {
            revision: initialBudgets.revision,
            scope: teamScope,
            period: "day",
            limitMicros: 1,
          },
          { requestId: `budget-tight-${randomUUID()}` },
        )
        assert.equal(
          await refusalCode(
            dave.client.calls.account.setBudget(
              {
                revision: tightBudget.revision,
                scope: teamScope,
                period: "month",
                limitMicros: 1,
              },
              { requestId: `budget-denied-${randomUUID()}` },
            ),
          ),
          "forbidden",
          "non-admin member cannot mutate budgets",
        )

        const adminWindow = await admin.window()
        try {
          const adminPage = adminWindow.page
          await advancedMode(adminPage, abort)
          await closeSettings(adminPage, abort)

          const channelItem = adminPage
            .locator(".workspace-sidebar")
            .getByText(projectName, { exact: true })
            .first()
          await channelItem.waitFor({ timeout: UI_TIMEOUT_MS })
          await channelItem.click()
          const row = adminPage.locator(`[data-session-row="${chatId}"]`).first()
          await row.waitFor({ timeout: UI_TIMEOUT_MS })
          await row.click()

          const callsBeforeBlock = aws.modelProvider.seen().length
          const blockedPrompt = `Turn blocked by tight team day budget ${runTag}`
          await mockCodex.queueTurn(SMOKE_MODEL_TURN)
          await sendInFocusedPane(adminPage, blockedPrompt)
          const blockedStatus = await gw.settle(admin, chatId, blockedPrompt)
          assert.ok(
            blockedStatus === "failed" || blockedStatus === "cancelled",
            `expected budget-exhausted turn to fail or cancel, got ${String(blockedStatus)}`,
          )
          const blockedView = await admin.client.calls.sessions.get({
            conversationId: chatId,
          })
          const blockedTurn = blockedView.messages.find(
            (each) => each.userText === blockedPrompt,
          ) as
            | {
                readonly budgetExhausted?: {
                  readonly scope: string
                  readonly period: string
                }
              }
            | undefined
          assert.equal(blockedTurn?.budgetExhausted?.scope, "team")
          assert.equal(blockedTurn?.budgetExhausted?.period, "day")
          assert.equal(
            aws.modelProvider.seen().length,
            callsBeforeBlock,
            "budget-exhausted turn never reached the model provider",
          )
          const stopBanner = adminPage.locator(
            '[data-pane-key][data-pane-focused] [data-usage-stop="team"]',
          )
          await stopBanner.first().waitFor({ timeout: UI_TIMEOUT_MS })
          assert.equal(
            ((await stopBanner.first().locator("span").textContent()) ?? "").trim(),
            "This team reached its cost limit.",
          )

          await admin.client.calls.account.setBudget(
            {
              revision: tightBudget.revision,
              scope: teamScope,
              period: "day",
              limitMicros: 100_000_000,
            },
            { requestId: `budget-raised-${randomUUID()}` },
          )

          const allowedPrompt = `Turn allowed after raising team day budget ${runTag}`
          await mockCodex.queueTurn(SMOKE_MODEL_TURN)
          await sendInFocusedPane(adminPage, allowedPrompt)
          assert.equal(await gw.settle(admin, chatId, allowedPrompt), "completed")
          const allowedView = await admin.client.calls.sessions.get({
            conversationId: chatId,
          })
          const allowedTurn = allowedView.messages.find(
            (each) => each.userText === allowedPrompt,
          )
          assert.ok(
            JSON.stringify(allowedTurn?.parts ?? []).includes("status=200"),
            "turn received HTTP 200 through gateway egress proxy",
          )
          assert.ok(
            aws.modelProvider
              .seen()
              .some(
                (record) =>
                  record.credential === "known" &&
                  record.account === "platform-team-egress",
              ),
            "egress proxy authenticated upstream call with team OpenAI key",
          )

          const dayMs = 86_400_000
          const nowMs = realTimer().wallNow?.() ?? 0
          const from = new Date(nowMs - dayMs).toISOString().slice(0, 10)
          const to = new Date(nowMs + 2 * dayMs).toISOString().slice(0, 10)
          const summary = await admin.client.calls.account.getUsageSummary({
            from,
            to,
            by: "organization",
          })
          assert.equal(typeof summary.total.costMicros, "number")
          const allSummaryRows = async (
            params: Parameters<typeof admin.client.calls.account.getUsageSummary>[0],
          ) => {
            const rows: Awaited<
              ReturnType<typeof admin.client.calls.account.getUsageSummary>
            >["rows"] = []
            let cursor: string | undefined
            do {
              const page = await admin.client.calls.account.getUsageSummary({
                ...params,
                ...(cursor ? { cursor } : {}),
              })
              rows.push(...page.rows)
              cursor = page.next ?? undefined
            } while (cursor)
            return rows
          }
          const allLedgerRows = async () => {
            const rows: Awaited<
              ReturnType<typeof admin.client.calls.account.listUsageModelRequests>
            >["rows"] = []
            let cursor: string | undefined
            do {
              const page = await admin.client.calls.account.listUsageModelRequests({
                limit: 200,
                cursor,
              })
              rows.push(...page.rows)
              cursor = page.cursor ?? undefined
            } while (cursor)
            return rows
          }

          const ledger = await allLedgerRows()
          assert.ok(
            ledger.length > 0,
            "modelUsage.list recorded the completed egress call",
          )

          const eve = await gw.inviteAndSignIn(admin, `eve-${runTag}@nessa.test`, {
            role: "member",
            displayName: "Eve",
          })
          try {
            const shareResource = { kind: "conversation" as const, id: chatId }
            const eveSubject = { kind: "person" as const, id: eve.principalId }
            assert.equal(
              await refusalCode(
                eve.client.calls.sessions.get({ conversationId: chatId }),
              ),
              "conversation_not_found",
              "non-member eve cannot read team chat before sharing",
            )
            const eveShare = await admin.client.calls.sharing.setShare(
              { resource: shareResource, subject: eveSubject, access: "use" },
              { requestId: `eve-use-${randomUUID()}` },
            )
            assert.equal(eveShare.applied, true)

            const teamRowsBefore = await allSummaryRows({ from, to, by: "team" })
            const teamCostBefore =
              teamRowsBefore.find((row) => row.subject.id === project.groupId)
                ?.costMicros ?? 0
            const seenBeforeEve = aws.modelProvider.seen().length

            const evePrompt = `Eve shared team turn ${runTag}`
            const eveWindow = await eve.window()
            try {
              const evePage = eveWindow.page
              await advancedMode(evePage, abort)
              await closeSettings(evePage, abort)
              const using = await openSharedChat(evePage, chatId, "use", abort)
              await mockCodex.queueTurn(SMOKE_MODEL_TURN)
              await using.locator("textarea").fill(evePrompt)
              await using.getByRole("button", { name: "Send", exact: true }).click({
                timeout: 15_000,
              })
              assert.equal(
                await gw.settle(admin, chatId, evePrompt),
                "completed",
                "eve's use-share turn sent from window completes on team egress key",
              )
              assert.deepEqual(
                eveWindow.errors(),
                [],
                "eve window ran without console or page errors",
              )
            } finally {
              await eveWindow.close()
            }
            const afterEve = await admin.client.calls.sessions.get({
              conversationId: chatId,
            })
            const eveTurn = afterEve.messages.find((each) => each.userText === evePrompt)
            assert.ok(
              JSON.stringify(eveTurn?.parts ?? []).includes("status=200"),
              "eve's shared turn received HTTP 200 through gateway egress proxy",
            )
            assert.equal(eveTurn?.turnFacts?.initiatorId, eve.principalId)
            assert.equal(eveTurn?.turnFacts?.owningGroupId, project.groupId)
            assert.equal(eveTurn?.turnFacts?.payerKind, "team")
            assert.equal(eveTurn?.turnFacts?.payerId, project.groupId)
            assert.equal(eveTurn?.turnFacts?.payerFallback, false)

            const eveRow = await waitFor(
              async () => {
                const eveLedger = await allLedgerRows()
                return (
                  eveLedger.find(
                    (row) =>
                      row.conversationId === chatId &&
                      row.initiatorId === eve.principalId &&
                      row.outcome === "settled",
                  ) ?? null
                )
              },
              (row) => row !== null,
              AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
              "settled usage ledger row for eve's shared turn",
            )
            assert.ok(eveRow, "modelUsage.list recorded eve's shared turn")
            assert.equal(eveRow.owningGroupId, project.groupId)
            assert.equal(eveRow.payerKind, "team")
            assert.equal(eveRow.payerId, project.groupId)
            assert.equal(eveRow.outcome, "settled")
            assert.ok(eveRow.costMicros > 0)

            const eveUpstream = aws.modelProvider
              .seen()
              .slice(seenBeforeEve)
              .find((record) => record.providerRequestId === eveRow.providerRequestId)
            assert.ok(
              eveUpstream &&
                eveUpstream.credential === "known" &&
                eveUpstream.account === "platform-team-egress",
              "eve's shared turn authenticated upstream with the owning team's OpenAI key",
            )

            const byPerson = await allSummaryRows({ from, to, by: "person" })
            const eveSummary = byPerson.find((row) => row.subject.id === eve.principalId)
            assert.ok(
              eveSummary && eveSummary.costMicros >= eveRow.costMicros,
              "usage.summary by person charges eve for the shared turn",
            )

            const byTeam = await allSummaryRows({ from, to, by: "team" })
            const teamSummary = byTeam.find((row) => row.subject.id === project.groupId)
            assert.ok(
              teamSummary && teamSummary.costMicros >= teamCostBefore + eveRow.costMicros,
              "usage.summary by team adds eve's shared turn cost to the owning team",
            )
          } finally {
            await eve.close()
          }

          assert.deepEqual(
            adminWindow.errors(),
            [],
            "budget admin window ran without console or page errors",
          )
        } finally {
          await adminWindow.close()
        }
        await admin.close()
        await dave.close()
      },
    )
  })
})
