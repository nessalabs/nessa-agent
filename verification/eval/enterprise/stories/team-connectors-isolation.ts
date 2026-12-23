import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, person, story, waitFor } from "../../src/index.ts"
import { startModelProvider } from "../fake-model-probe.ts"
import { FormBrowser, startFakeTeamOAuth } from "../fake-team-oauth.ts"
import { replyTurn, settleTurn, setupTeamWithMembers } from "../group-turns.ts"
import { newChat } from "../../src/client-steps.ts"

const TEAM_CONNECTOR_NAME = "teamtools"
const TEAM_ACCOUNT = "team-admin@team.test"
const LATE_PAUSE_MS = 12_000
const SAID_CONNECTOR = "Team connector answered for: "

const CONNECTOR_TURN = {
  steps: [
    {
      do: "tool",
      title: "whoami",
      call: {
        server: TEAM_CONNECTOR_NAME,
        tool: "whoami",
        arguments: {},
      },
      save: "who",
    },
    { do: "text", chunks: [SAID_CONNECTOR, "${who.account}"] },
    { do: "end" },
  ],
}

const LATE_CONNECTOR_TURN = {
  steps: [
    { do: "pause", ms: LATE_PAUSE_MS },
    {
      do: "tool",
      title: "whoami",
      call: {
        server: TEAM_CONNECTOR_NAME,
        tool: "whoami",
        arguments: {},
      },
      save: "who",
    },
    { do: "text", chunks: [SAID_CONNECTOR, "${who.account}"] },
    { do: "end" },
  ],
}

type AuditRecord = {
  readonly conversationId?: string
  readonly connectorId?: string
  readonly method?: string
  readonly executionId?: string
  readonly initiator?: { readonly principalId?: string }
  readonly decision?: {
    readonly allowed?: boolean
    readonly policies?: readonly string[]
  }
}

function connectorDecisions(
  namespace: string,
  conversationId: string,
): readonly AuditRecord[] {
  const dir = join(namespace, "conversations", "audit", "connector-use")
  if (!existsSync(dir)) return []
  return readdirSync(dir)
    .map((name) => JSON.parse(readFileSync(join(dir, name), "utf8")) as AuditRecord)
    .filter((each) => each.conversationId === conversationId)
}

function saidText(
  turn: { readonly parts?: readonly { readonly text?: string }[] } | undefined,
) {
  return (turn?.parts ?? []).map((part) => part.text ?? "").join("")
}

export default story(
  {
    rule: "CONN-008",
    scenario: "team-connectors-only-and-mid-turn-detach",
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
        member: person({ role: "member" }),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    const provider = await startFakeTeamOAuth(() => world.clock.wallNow())
    try {
      const modelProvider = await startModelProvider()
      try {
        await world.server.restart({
          env: {
            ...provider.environment,
            NESSA_EGRESS_ANTHROPIC_URL: modelProvider.anthropicUrl,
            NESSA_EGRESS_OPENAI_URL: modelProvider.openaiUrl,
            NESSA_EGRESS_REPORT_ACCOUNTS: modelProvider.reportAccountsPath,
          },
        })
        assert.ok(world.gateway, "world has a gateway")

        const admin = await people.owner.client()
        const member = await people.member.client()
        const team = await setupTeamWithMembers({
          admin,
          members: [people.member],
          agent: agents.codex,
          name: "tc",
          seed,
        })

        const created = await admin.calls.organization.createConnector({
          revision: (await admin.calls.organization.listConnectors()).revision,
          ownerId: team.groupId,
          kind: "remote_mcp",
          name: TEAM_CONNECTOR_NAME,
          url: provider.resource,
        })
        const connectorId = created.connectorId

        provider.consentAs(TEAM_ACCOUNT)
        const authorized = await admin.calls.organization.authorizeConnector({
          revision: (await admin.calls.organization.listConnectors()).revision,
          connectorId,
        })
        assert.equal(authorized.status, "pending_consent")
        assert.ok(authorized.consentUrl, "pending_consent includes consentUrl")
        const browser = new FormBrowser()
        const startPage = await browser.get(authorized.consentUrl)
        assert.equal(startPage.status, 200)
        const continued = await browser.get(authorized.consentUrl, {
          method: "POST",
          body: "action=confirm",
        })
        assert.equal(continued.status, 303)
        assert.ok(continued.location)
        const callbackUrl = provider.approve(continued.location)
        assert.ok(callbackUrl)
        const callback = await browser.get(callbackUrl)
        assert.equal(callback.status, 303)
        assert.ok(callback.location)
        const confirmUrl = new URL(callback.location, world.gateway.url).href
        const confirmPage = await browser.get(confirmUrl)
        assert.equal(confirmPage.status, 200)
        const attemptField = /name=attempt value="([^"]+)"/.exec(confirmPage.text)?.[1]
        const confirmField = /name=confirm value="([^"]+)"/.exec(confirmPage.text)?.[1]
        assert.ok(
          attemptField && confirmField,
          "confirm page includes attempt and confirm tokens",
        )
        const confirmed = await browser.get(
          new URL("/oauth/confirm", callbackUrl).toString(),
          {
            method: "POST",
            body: new URLSearchParams({
              attempt: attemptField,
              confirm: confirmField,
              action: "confirm",
            }).toString(),
          },
        )
        assert.equal(confirmed.status, 200)

        await admin.calls.organization.addAgentProfileConnector({
          revision: (await admin.calls.organization.listAgentProfiles()).revision,
          profileId: team.profileId,
          connectorId,
        })

        const personalChat = randomUUID()
        await newChat(member, {
          conversationId: personalChat,
          agent: agents.codex.kind,
        })
        await replyTurn({
          client: member,
          agent: agents.codex,
          conversationId: personalChat,
          prompt: `tc-personal-open-${seed}`,
          reply: `tc-personal-ready-${seed}`,
          abort,
        })

        const teamChannel = (
          await member.calls.projects.create(
            {
              name: `tc-connectors-${seed}`,
              agent: agents.codex.kind,
              model: team.model,
              coordinator: false,
            },
            { requestId: `tc-channel-${seed}` },
          )
        ).channel
        await member.calls.organization.setOwner(
          { channelId: teamChannel.channelId, to: team.owner, profileId: team.profileId },
          { requestId: `tc-transfer-${seed}` },
        )

        const teamChat = randomUUID()
        await newChat(member, {
          conversationId: teamChat,
          agent: agents.codex.kind,
          channelId: teamChannel.channelId,
        })
        await member.calls.sessions.setProfile({
          conversationId: teamChat,
          profileId: team.profileId,
        })
        await replyTurn({
          client: member,
          agent: agents.codex,
          conversationId: teamChat,
          prompt: `tc-team-open-${seed}`,
          reply: `tc-team-ready-${seed}`,
          abort,
        })

        const window = await people.member.window()
        try {
          const page = window.page
          const sendInWindow = async (conversationId: string, prompt: string) => {
            const row = page.locator(`[data-session-row="${conversationId}"]`).first()
            if ((await row.count()) === 0 && conversationId === teamChat) {
              const channelItem = page
                .locator(".workspace-sidebar")
                .getByText(`tc-connectors-${seed}`, { exact: true })
                .first()
              await channelItem.waitFor({ timeout: 30_000 })
              await channelItem.click()
            }
            await row.waitFor({ timeout: 30_000 })
            await waitFor(
              async () => {
                const open = (await row.getAttribute("data-selected")) !== null
                if (!open) await row.click()
                return open
              },
              (open) => open,
              AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
              `the window to open ${conversationId}`,
            )
            const composer = page
              .locator("[data-pane-key][data-pane-focused] textarea")
              .first()
            await composer.waitFor({ timeout: 15_000 })
            await composer.fill(prompt)
            await composer.press("Enter")
          }

          const settleRetry = async (conversationId: string, prompt: string) => {
            const chain = await waitFor(
              async () =>
                (await member.conversation.read(conversationId)).messages.filter(
                  (each) => each.userText === prompt,
                ),
              (turns) => turns.length > 1 && turns.at(-1)?.status === "completed",
              AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
              `the gateway's retry of ${JSON.stringify(prompt)} to complete`,
            )
            assert.ok(chain.at(-1)?.resumedFrom, "the second turn is a retry")
          }

          const crossedFrom = provider.requests().length
          const crossedPrompt = `personal chat connector check ${seed}`
          await agents.codex.queueTurn(CONNECTOR_TURN)
          await sendInWindow(personalChat, crossedPrompt)
          assert.equal(
            await settleTurn(member, personalChat, crossedPrompt, abort),
            "failed",
          )
          assert.equal(
            provider.requests().length,
            crossedFrom,
            "personal chat turn never reached the team connector provider",
          )
          await settleRetry(personalChat, crossedPrompt)

          const beforeCalls = provider.calls().length
          const firstPrompt = `team connector whoami ${seed}`
          await agents.codex.queueTurn(CONNECTOR_TURN)
          await sendInWindow(teamChat, firstPrompt)
          const firstStatus = await settleTurn(member, teamChat, firstPrompt, abort)
          const firstView = await member.calls.sessions.get({ conversationId: teamChat })
          const answered = firstView.messages.find(
            (each) => each.userText === firstPrompt,
          )
          assert.equal(
            firstStatus,
            "completed",
            JSON.stringify({
              answered,
              requests: provider.requests(),
              calls: provider.calls(),
            }),
          )
          assert.ok(
            saidText(answered).includes(`${SAID_CONNECTOR}${TEAM_ACCOUNT}`),
            `team chat answered for ${TEAM_ACCOUNT}`,
          )
          const made = provider.calls().slice(beforeCalls)
          assert.equal(made.length, 1)
          assert.equal(made[0]?.account, TEAM_ACCOUNT)

          const decisions = connectorDecisions(world.gateway.namespace, teamChat)
          const allowed = decisions.find(
            (each) =>
              each.decision?.allowed &&
              each.method === "tools/call" &&
              each.executionId === answered?.executionId,
          )
          assert.ok(allowed, "allowed connector call audited")
          assert.equal(allowed.connectorId, connectorId)
          assert.equal(allowed.method, "tools/call")
          assert.ok(allowed.executionId)
          assert.equal(allowed.initiator?.principalId, people.member.principalId)
          assert.ok(allowed.decision?.policies?.includes("connector.use"))

          const latePrompt = `team connector late detach ${seed}`
          await agents.codex.queueTurn(LATE_CONNECTOR_TURN)
          const sentAt = world.clock.wallNow()
          await sendInWindow(teamChat, latePrompt)
          await waitFor(
            async () => {
              const view = await member.calls.sessions.get({ conversationId: teamChat })
              return view.messages.some(
                (each) => each.userText === latePrompt && each.status === "running",
              )
            },
            (running) => running,
            AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
            "late connector turn to enter running state",
          )

          await admin.calls.organization.removeAgentProfileConnector({
            revision: (await admin.calls.organization.listAgentProfiles()).revision,
            profileId: team.profileId,
            connectorId,
          })
          assert.ok(
            world.clock.wallNow() - sentAt < LATE_PAUSE_MS,
            "connector detached before the late turn's pause elapsed",
          )

          const detachedFrom = provider.calls().length
          assert.equal(await settleTurn(member, teamChat, latePrompt, abort), "failed")
          const lateView = await member.calls.sessions.get({ conversationId: teamChat })
          const refused = lateView.messages.find((each) => each.userText === latePrompt)
          assert.equal(saidText(refused).includes(SAID_CONNECTOR), false)
          assert.ok(JSON.stringify(refused ?? {}).includes("connector_use_denied"))
          assert.equal(provider.calls().length, detachedFrom)

          const refusedRecord = connectorDecisions(
            world.gateway.namespace,
            teamChat,
          ).find((each) => each.decision?.allowed === false && Boolean(each.executionId))
          assert.ok(refusedRecord)
          assert.equal(refusedRecord.initiator?.principalId, people.member.principalId)

          await settleRetry(teamChat, latePrompt)
          const afterPrompt = `team connector after detach ${seed}`
          await agents.codex.queueTurn(CONNECTOR_TURN)
          await sendInWindow(teamChat, afterPrompt)
          assert.equal(await settleTurn(member, teamChat, afterPrompt, abort), "failed")
          const nextView = await member.calls.sessions.get({ conversationId: teamChat })
          const nextTurn = nextView.messages.find((each) => each.userText === afterPrompt)
          assert.equal(saidText(nextTurn).includes(SAID_CONNECTOR), false)
          assert.equal(
            JSON.stringify(nextTurn ?? {}).includes("connector_use_denied"),
            false,
          )
        } finally {
          await window.close()
        }
      } finally {
        await modelProvider.close()
      }
    } finally {
      await provider.close()
    }
  },
)
