import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  person,
  story,
  waitFor,
  type PersonClient,
} from "../../src/index.ts"
import { assertSmokeAnswer, parseSmokeAnswer, smokeTurn } from "../egress-smoke.ts"
import { setOrgOpenAiKey, withModelProvider } from "../fake-model-probe.ts"
import { defaultModelOf, refusalCode, replyTurn, settleTurn } from "../group-turns.ts"
import { openSharedChat } from "../share-window.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const DAY_MS = 86_400_000
const LEDGER_SETTLE_TIMEOUT_MS = 15_000
const SAID_SMOKE = "Shared team use answered: "
const SMOKE_TURN = smokeTurn(SAID_SMOKE)
const dayOf = (at: number) => new Date(at).toISOString().slice(0, 10)

async function allUsageRows(
  admin: PersonClient,
  params: Parameters<PersonClient["usage"]["summary"]>[0],
) {
  const rows: Awaited<ReturnType<PersonClient["usage"]["summary"]>>["rows"] = []
  let cursor: string | undefined
  let first: Awaited<ReturnType<PersonClient["usage"]["summary"]>> | undefined
  do {
    const page = await admin.calls.account.getUsageSummary({
      ...params,
      ...(cursor ? { cursor } : {}),
    })
    first ??= page
    rows.push(...page.rows)
    cursor = page.next ?? undefined
  } while (cursor)
  assert.ok(first, "usage.summary returned a page")
  return { ...first, rows }
}

export default story(
  {
    rule: "SHARE-004",
    scenario: "use-share-runs-on-team-key-and-bills-recipient",
    needs: [
      "world.local",
      "people.many",
      "people.window",
      "world.window.chromium",
      "agent.mock",
    ],
    world: {
      gateway: gateway.local(),
      people: {
        owner: person({ role: "owner" }),
        recipient: person(),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    await withModelProvider(world, async (provider) => {
      const admin = await people.owner.client()
      const recipient = await people.recipient.client()
      const base = `share-use-${seed}`
      const teamAccount = `${base}-alpha-key`

      const listed = await admin.calls.organization.listGroups()
      const root = listed.groups.find((each) => each.parentId === null)
      assert.ok(root, "organization root group exists")
      await setOrgOpenAiKey(admin, root.id, `${base}-org-key`)

      const teamA = await admin.calls.organization.createGroup({
        revision: (await admin.calls.organization.listGroups()).revision,
        parentId: root.id,
        name: `${base} alpha`,
      })
      const teamB = await admin.calls.organization.createGroup({
        revision: (await admin.calls.organization.listGroups()).revision,
        parentId: root.id,
        name: `${base} beta`,
      })
      const ownerSession = await admin.calls.connection.get()
      assert.ok(ownerSession.membershipId, "owner has a membership id")
      assert.ok(people.recipient.membershipId, "recipient has a membership id")
      await admin.calls.organization.addGroupMember({
        revision: (await admin.calls.organization.listGroups()).revision,
        groupId: teamA.groupId,
        membershipId: ownerSession.membershipId,
      })
      await admin.calls.organization.addGroupMember({
        revision: (await admin.calls.organization.listGroups()).revision,
        groupId: teamB.groupId,
        membershipId: people.recipient.membershipId,
      })

      const model = await defaultModelOf(admin, agents.codex)
      const profiles = await admin.calls.organization.listAgentProfiles({
        ownerId: teamA.groupId,
      })
      const savedProfile = await admin.calls.organization.saveAgentProfile({
        revision: profiles.revision,
        ownerId: teamA.groupId,
        name: `${base} profile`,
        agent: "codex",
        model,
      })
      const modelAccount = await admin.calls.account.listModelKeys({
        groupId: teamA.groupId,
      })
      await admin.calls.account.setModelKey(
        {
          revision: modelAccount.revision,
          groupId: teamA.groupId,
          provider: "openai",
          apiKey: provider.key(teamAccount),
        },
        { requestId: `${base}-team-key` },
      )

      const channel = (
        await admin.calls.projects.create(
          {
            name: `${base} project`,
            agent: agents.codex.kind,
            model,
            coordinator: false,
          },
          { requestId: `${base}-channel` },
        )
      ).channel
      await admin.calls.organization.setOwner(
        {
          channelId: channel.channelId,
          to: { kind: "group", id: teamA.groupId },
          profileId: savedProfile.profileId,
        },
        { requestId: `${base}-transfer` },
      )

      const teamChat = randomUUID()
      await newChat(admin, {
        conversationId: teamChat,
        agent: agents.codex.kind,
        channelId: channel.channelId,
      })
      await admin.calls.sessions.setProfile({
        conversationId: teamChat,
        profileId: savedProfile.profileId,
      })
      await replyTurn({
        client: admin,
        agent: agents.codex,
        conversationId: teamChat,
        prompt: `${base} opening`,
        reply: `${base} ready`,
        abort,
      })

      const resource = { kind: "conversation" as const, id: teamChat }
      const recipientSubject = {
        kind: "person" as const,
        id: people.recipient.principalId,
      }

      assert.equal(
        await refusalCode(recipient.calls.sessions.get({ conversationId: teamChat })),
        "conversation_not_found",
        "non-member cannot read team chat before sharing",
      )

      const commentShare = await admin.calls.sharing.setShare(
        { resource, subject: recipientSubject, access: "comment" },
        { requestId: `${base}-grant-comment` },
      )
      assert.equal(commentShare.applied, true)
      assert.equal(
        await refusalCode(sendText(recipient, teamChat, `${base} comment denied`)),
        "share_comment_only",
        "comment share refuses driving a team chat with share_comment_only",
      )

      const useShare = await admin.calls.sharing.setShare(
        {
          resource,
          subject: recipientSubject,
          access: "use",
          expectedRevision: commentShare.revision,
        },
        { requestId: `${base}-grant-use` },
      )
      assert.equal(useShare.applied, true)

      const sharedPrompt = `${base} recipient turn`
      const recipientWindow = await people.recipient.window()
      try {
        const recipientPage = recipientWindow.page
        await advancedMode(recipientPage, abort)
        await closeSettings(recipientPage, abort)
        const using = await openSharedChat(recipientPage, teamChat, "use", abort)
        await agents.codex.queueTurn(SMOKE_TURN)
        await using.locator("textarea").fill(sharedPrompt)
        await using.getByRole("button", { name: "Send", exact: true }).click({
          timeout: 15_000,
        })
        assert.equal(
          await settleTurn(admin, teamChat, sharedPrompt, abort),
          "completed",
          "recipient use-share turn sent from window completes on team egress key",
        )
        assert.deepEqual(
          recipientWindow.errors(),
          [],
          "recipient window ran without console or page errors",
        )
      } finally {
        await recipientWindow.close()
      }

      const afterTurn = await admin.calls.sessions.get({ conversationId: teamChat })
      const sharedTurn = afterTurn.messages.find((each) => each.userText === sharedPrompt)
      assert.ok(sharedTurn, "recipient turn recorded in team chat")
      const answer = assertSmokeAnswer(
        parseSmokeAnswer(SAID_SMOKE, sharedTurn.parts),
        provider.seen(),
        { account: teamAccount, execution: sharedTurn.executionId },
      )
      assert.equal(
        sharedTurn.turnFacts?.initiatorId,
        people.recipient.principalId,
        "turnFacts records recipient as initiator",
      )
      assert.equal(
        sharedTurn.turnFacts?.owningGroupId,
        teamA.groupId,
        "turnFacts records owning team",
      )
      assert.equal(sharedTurn.turnFacts?.payerKind, "team")
      assert.equal(sharedTurn.turnFacts?.payerId, teamA.groupId)
      assert.equal(sharedTurn.turnFacts?.payerFallback, false)

      const now = world.clock.wallNow()
      const range = { from: dayOf(now - DAY_MS), to: dayOf(now + 2 * DAY_MS) }
      const fromMs = Date.parse(`${range.from}T00:00:00Z`)
      const ledgerRow = await waitFor(
        async () => {
          const ledger = await admin.calls.account.listUsageModelRequests({
            sinceMs: fromMs,
            limit: 200,
          })
          return (
            ledger.rows.find(
              (row) =>
                row.conversationId === teamChat &&
                row.providerRequestId === answer.providerRequestId &&
                row.outcome === "settled",
            ) ?? null
          )
        },
        (row) => row !== null,
        AbortSignal.any([abort, AbortSignal.timeout(LEDGER_SETTLE_TIMEOUT_MS)]),
        `settled usage row for ${answer.providerRequestId}`,
      )
      assert.ok(ledgerRow, "modelUsage.list recorded recipient's shared turn")
      assert.equal(
        ledgerRow.initiatorId,
        people.recipient.principalId,
        "ledger charges the recipient who drove the turn",
      )
      assert.equal(
        ledgerRow.owningGroupId,
        teamA.groupId,
        "ledger attributes usage to the chat's owning team",
      )
      assert.equal(ledgerRow.payerKind, "team")
      assert.equal(ledgerRow.payerId, teamA.groupId)
      assert.equal(ledgerRow.outcome, "settled")
      assert.ok(ledgerRow.costMicros > 0, "settled turn recorded positive cost")

      const byPerson = await allUsageRows(admin, { ...range, by: "person" })
      const recipientRow = byPerson.rows.find(
        (row) => row.subject.id === people.recipient.principalId,
      )
      assert.ok(recipientRow, "usage.summary by person lists the recipient")
      assert.ok(
        recipientRow.costMicros >= ledgerRow.costMicros,
        "recipient person summary includes the shared turn cost",
      )
      assert.ok(recipientRow.requests >= 1)

      const byTeam = await allUsageRows(admin, { ...range, by: "team" })
      const teamARow = byTeam.rows.find((row) => row.subject.id === teamA.groupId)
      const teamBRow = byTeam.rows.find((row) => row.subject.id === teamB.groupId)
      assert.ok(teamARow, "usage.summary by team lists the owning team")
      assert.ok(
        teamARow.costMicros >= ledgerRow.costMicros,
        "owning team summary includes the shared turn cost",
      )
      assert.equal(
        teamBRow?.costMicros ?? 0,
        0,
        "recipient's own team is not billed for another team's shared chat",
      )

      const personalChat = randomUUID()
      await newChat(admin, {
        conversationId: personalChat,
        agent: agents.codex.kind,
      })
      await admin.calls.sharing.setShare(
        {
          resource: { kind: "conversation", id: personalChat },
          subject: recipientSubject,
          access: "use",
        },
        { requestId: `${base}-personal-use` },
      )
      assert.equal(
        await refusalCode(sendText(recipient, personalChat, `${base} personal denied`)),
        "forbidden",
        "personal subscription chat still refuses use-share driving",
      )

      await admin.calls.sharing.revokeShare(
        { resource, subject: recipientSubject, expectedRevision: useShare.revision },
        { requestId: `${base}-revoke-use` },
      )
      const callsBeforeRevoke = provider.seen().length
      assert.equal(
        await refusalCode(sendText(recipient, teamChat, `${base} after revoke`)),
        "conversation_not_found",
        "revoking the use share refuses further driving with conversation_not_found",
      )
      assert.equal(
        provider.seen().length,
        callsBeforeRevoke,
        "revoked turn made no upstream model call",
      )
    })
  },
)
