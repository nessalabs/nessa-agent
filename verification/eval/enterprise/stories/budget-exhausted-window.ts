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
      const view = await client.conversation.read(conversationId)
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

      const listed = await owner.groups.list()
      const root = listed.groups.find((each) => each.parentId === null)
      assert.ok(root, "organization root group exists")
      await setOrgOpenAiKey(owner, root.id, `${base}-org-key`)

      const team = await owner.groups.create(
        (await owner.groups.list()).revision,
        root.id,
        `${base} team`,
      )
      const session = await owner.auth.session()
      await owner.groups.addMember(
        (await owner.groups.list()).revision,
        team.groupId,
        session.membershipId,
      )

      const model = await defaultModelOf(owner, agents.codex)
      const profiles = await owner.team.profiles(team.groupId)
      const saved = await owner.team.saveProfile(profiles.revision, {
        ownerId: team.groupId,
        name: `${base} profile`,
        agent: "codex",
        model,
      })
      const owned = await owner.modelAccounts.get(team.groupId)
      await owner.modelAccounts.setKey(
        `${base}-key`,
        owned.revision,
        team.groupId,
        "openai",
        provider.key(account),
      )

      const channel = await owner.channels.create({
        requestId: `${base}-channel`,
        name: `${base} project`,
        agent: agents.codex.kind,
        model,
        coordinator: false,
      })
      await owner.channels.transfer({
        requestId: `${base}-transfer`,
        channelId: channel.channelId,
        to: { kind: "group", id: team.groupId },
        profileId: saved.profileId,
      })

      const conversationId = randomUUID()
      await owner.conversation.create({
        conversationId,
        agent: agents.codex.kind,
        channelId: channel.channelId,
      })
      await owner.team.setProfile(conversationId, saved.profileId)
      await replyTurn({
        client: owner,
        agent: agents.codex,
        conversationId,
        prompt: `budget-exhausted open ${seed}`,
        reply: `budget-exhausted ready ${seed}`,
        abort,
      })

      const scope = { kind: "team" as const, id: team.groupId }
      const limits = await owner.budgets.list()
      await owner.budgets.set(`${base}-limit`, limits.revision, scope, "day", 1)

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
        const field = pane.locator("[data-composer-field]").first()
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

        const currentLimits = await owner.budgets.list()
        await owner.budgets.remove(
          `${base}-unlimit`,
          currentLimits.revision,
          scope,
          "day",
        )

        const afterPrompt = `budget-exhausted after limit ${seed}`
        await agents.codex.queueTurn(SMOKE_TURN)
        await owner.conversation.submit(
          owner.conversation.prepare(conversationId, afterPrompt),
        )
        const status = await settleTurn(owner, conversationId, afterPrompt, abort)
        assert.equal(status, "completed")

        const finalView = await owner.conversation.read(conversationId)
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
