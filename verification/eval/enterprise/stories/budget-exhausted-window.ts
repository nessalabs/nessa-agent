import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import {
  gateway,
  mock,
  person,
  story,
  waitFor,
  type PersonClient,
} from "../../src/index.ts"
import {
  setOrgOpenAiKey,
  withModelProvider,
  type ModelCallRecord,
} from "../fake-model-probe.ts"
import { defaultModelOf, replyTurn, settleTurn } from "../group-turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const UI_TIMEOUT_MS = 30_000
const DAY_MS = 86_400_000
const SAID_SMOKE = "Enterprise smoke answered: "

const SMOKE_TURN = {
  steps: [
    { do: "model", stream: true, save: "smoke" },
    { do: "credential", save: "token" },
    {
      do: "text",
      chunks: [
        SAID_SMOKE,
        "status=${smoke.status} provider=${smoke.responseId} credential=${smoke.credential} token=${token}",
      ],
    },
    { do: "end" },
  ],
}

function smokeStatus(parts: readonly { readonly text?: string }[] | undefined): number {
  const text = JSON.stringify(parts ?? [])
  const at = text.indexOf(SAID_SMOKE)
  if (at < 0) return Number.NaN
  return Number(/status=(\d+)/.exec(text.slice(at))?.[1] ?? Number.NaN)
}

async function openConversationRow(
  client: PersonClient,
  conversationId: string,
  userText: string,
  abort: AbortSignal,
) {
  return waitFor(
    async () => {
      const view = await client.calls.sessions.get({ conversationId })
      const turn = view.messages.find((each) => each.userText === userText)
      return turn && ["completed", "failed", "cancelled"].includes(turn.status)
        ? { view, turn }
        : null
    },
    (found) => found !== null,
    AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
    `turn ${JSON.stringify(userText)} to end`,
  )
}

export default story(
  {
    rule: "USAGE-007",
    scenario: "chat-wire",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    await withModelProvider(world, async (provider) => {
      const owner = await people.owner.app()
      const base = `eval-be-${seed}`
      const account = `${base}-team`

      const listed = await owner.calls.organization.listGroups()
      const root = listed.groups.find((each) => each.parentId === null)
      assert.ok(root, "organization root group exists")
      await setOrgOpenAiKey(owner, root.id, `${base}-org-key`)

      const team = await owner.calls.organization.createGroup({
        revision: (await owner.calls.organization.listGroups()).revision,
        parentId: root.id,
        name: `${base} team`,
      })
      const session = await owner.calls.connection.get()
      await owner.calls.organization.addGroupMember({
        revision: (await owner.calls.organization.listGroups()).revision,
        groupId: team.groupId,
        membershipId: session.membershipId,
      })

      const model = await defaultModelOf(owner, agents.codex)
      const profiles = await owner.calls.organization.listAgentProfiles({
        ownerId: team.groupId,
      })
      const saved = await owner.calls.organization.saveAgentProfile({
        revision: profiles.revision,
        ownerId: team.groupId,
        name: `${base} profile`,
        agent: "codex",
        model,
      })
      const owned = await owner.calls.account.listModelKeys({ groupId: team.groupId })
      await owner.calls.account.setModelKey(
        {
          revision: owned.revision,
          groupId: team.groupId,
          provider: "openai",
          apiKey: provider.key(account),
        },
        { requestId: `${base}-key` },
      )

      const channel = (
        await owner.calls.projects.create(
          {
            name: `${base} project`,
            agent: agents.codex.kind,
            model,
            coordinator: false,
          },
          { requestId: `${base}-channel` },
        )
      ).channel
      await owner.calls.organization.setOwner(
        {
          channelId: channel.channelId,
          to: { kind: "group", id: team.groupId },
          profileId: saved.profileId,
        },
        { requestId: `${base}-transfer` },
      )

      const conversationId = randomUUID()
      await newChat(owner, {
        conversationId,
        agent: agents.codex.kind,
        channelId: channel.channelId,
      })
      await owner.calls.sessions.setProfile({
        conversationId,
        profileId: saved.profileId,
      })
      await replyTurn({
        client: owner,
        agent: agents.codex,
        conversationId,
        prompt: `budget-exhausted open ${seed}`,
        reply: `budget-exhausted ready ${seed}`,
        abort,
      })

      const scope = { kind: "team" as const, id: team.groupId }
      const limits = await owner.calls.account.listBudgets()
      await owner.calls.account.setBudget(
        { revision: limits.revision, scope, period: "day", limitMicros: 1 },
        { requestId: `${base}-limit` },
      )

      const window = await people.owner.window()
      try {
        const page = window.page
        const row = page.locator(`[data-session-row="${conversationId}"]`).first()
        const channelItem = page
          .locator(".workspace-sidebar")
          .getByText(`${base} project`, { exact: true })
          .first()
        await channelItem.waitFor({ timeout: UI_TIMEOUT_MS })
        await channelItem.click()
        await row.waitFor({ timeout: UI_TIMEOUT_MS })
        await row.click()

        const before = world.clock.wallNow()
        const refusedPrompt = `budget-exhausted refused ${seed}`
        await agents.codex.queueTurn(SMOKE_TURN)
        const pane = page.locator("[data-pane-key][data-pane-focused]")
        const field = pane.locator("textarea").first()
        await field.waitFor({ timeout: 15_000 })
        await field.fill(refusedPrompt)
        await pane.getByRole("button", { name: "Send", exact: true }).click({
          timeout: 10_000,
        })

        const ended = await openConversationRow(
          owner,
          conversationId,
          refusedPrompt,
          abort,
        )
        assert.ok(ended)
        const { turn } = ended
        assert.ok(
          turn.status === "failed" || turn.status === "cancelled",
          `refused turn ended ${turn.status}`,
        )
        const refusedTurn = turn as unknown as {
          readonly budgetExhausted?: {
            readonly scope: string
            readonly period: string
            readonly periodEndMs: number
          }
          readonly authenticationRequired?: unknown
          readonly usageLimit?: unknown
        }
        const exhausted = refusedTurn.budgetExhausted
        assert.ok(exhausted, "refused turn carries budgetExhausted")
        assert.equal(
          refusedTurn.authenticationRequired,
          undefined,
          "refused turn is not marked authenticationRequired",
        )
        assert.equal(
          refusedTurn.usageLimit,
          undefined,
          "refused turn is not marked usageLimit",
        )
        assert.equal(exhausted.scope, "team")
        assert.equal(exhausted.period, "day")
        const ends = [before - 60_000, before, world.clock.wallNow()].map(
          (at) => (Math.floor(at / DAY_MS) + 1) * DAY_MS,
        )
        assert.ok(
          ends.includes(exhausted.periodEndMs),
          `periodEndMs ${exhausted.periodEndMs} is UTC midnight`,
        )
        assert.equal(smokeStatus(turn.parts), Number.NaN)

        const line = pane.locator("[data-usage-stop]")
        await line.first().waitFor({ timeout: 15_000 })
        assert.equal(await line.count(), 1)
        assert.equal(await line.first().getAttribute("data-usage-stop"), "team")
        assert.equal(
          ((await line.first().locator("span").textContent()) ?? "").trim(),
          "This team reached its cost limit.",
        )

        const currentLimits = await owner.calls.account.listBudgets()
        await owner.calls.account.deleteBudget(
          { revision: currentLimits.revision, scope, period: "day" },
          { requestId: `${base}-unlimit` },
        )

        const afterPrompt = `budget-exhausted after limit ${seed}`
        await agents.codex.queueTurn(SMOKE_TURN)
        await sendText(owner, conversationId, afterPrompt)
        const status = await settleTurn(owner, conversationId, afterPrompt, abort)
        assert.equal(status, "completed")

        const finalView = await owner.calls.sessions.get({ conversationId })
        const nextTurn = finalView.messages.find((each) => each.userText === afterPrompt)
        assert.ok(nextTurn)
        assert.equal(smokeStatus(nextTurn.parts), 200)
        const seen: readonly ModelCallRecord[] = provider.seen()
        assert.ok(
          seen.some(
            (record) => record.credential === "known" && record.account === account,
          ),
          "turn after limit removal reached model provider with team key",
        )
        const exhaustedCount = finalView.messages.filter((each) =>
          Boolean(
            (each as unknown as { readonly budgetExhausted?: unknown }).budgetExhausted,
          ),
        ).length
        assert.equal(exhaustedCount, 1)
      } finally {
        await window.close()
      }
    })
  },
)
