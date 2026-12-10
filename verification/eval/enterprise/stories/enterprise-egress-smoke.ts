import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, person, story, waitFor } from "../../src/index.ts"
import {
  setOrgOpenAiKey,
  withModelProvider,
  type ModelCallRecord,
} from "../fake-model-probe.ts"
import { defaultModelOf, replyTurn, settleTurn } from "../group-turns.ts"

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

type SmokeAnswer = {
  readonly status: number
  readonly providerRequestId: string | null
  readonly credential: string | null
  readonly token: string | null
}

function parseSmokeAnswer(
  parts: readonly { readonly text?: string }[] | undefined,
): SmokeAnswer | null {
  const text = JSON.stringify(parts ?? [])
  const at = text.indexOf(SAID_SMOKE)
  if (at < 0) return null
  const tail = text.slice(at)
  return {
    status: Number(/status=(\d+)/.exec(tail)?.[1] ?? Number.NaN),
    providerRequestId: /provider=(req_fake_\d+)/.exec(tail)?.[1] ?? null,
    credential: /credential=([0-9a-f]{16}|none)/.exec(tail)?.[1] ?? null,
    token: /token=([A-Za-z0-9._-]+)/.exec(tail)?.[1] ?? null,
  }
}

function claimsOf(token: string | null): { readonly turn?: string } | null {
  const [, body] = (token ?? "").split(".")
  try {
    return JSON.parse(Buffer.from(body ?? "", "base64url").toString("utf8")) as {
      readonly turn?: string
    }
  } catch {
    return null
  }
}

function assertSmokeAnswer(
  answer: SmokeAnswer | null,
  seen: readonly ModelCallRecord[],
  expected: { readonly account: string; readonly execution: string },
): SmokeAnswer {
  assert.ok(answer, "smoke turn reported a model answer")
  assert.equal(answer.status, 200)
  assert.ok(
    answer.token?.startsWith("nt1."),
    `turn token starts with nt1.: ${answer.token}`,
  )
  assert.equal(claimsOf(answer.token)?.turn, expected.execution)
  const upstream = seen.find(
    (record) => record.providerRequestId === answer.providerRequestId,
  )
  assert.ok(upstream, `fake provider saw ${answer.providerRequestId}`)
  assert.equal(upstream.credential, "known")
  assert.equal(upstream.account, expected.account)
  if (upstream.fingerprint && answer.credential) {
    assert.notEqual(
      upstream.fingerprint.slice(0, 12),
      answer.credential.slice(0, 12),
      "agent's own credential never reached the provider",
    )
  }
  return answer
}

export default story(
  {
    rule: "TTOKEN-010",
    scenario: "local-team-egress-smoke",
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
      const base = `eval-es-${seed}`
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

      const teamChannel = await owner.channels.create({
        requestId: `${base}-team-channel`,
        name: `${base} project`,
        agent: agents.codex.kind,
        model,
        coordinator: false,
      })
      await owner.channels.transfer({
        requestId: `${base}-team-transfer`,
        channelId: teamChannel.channelId,
        to: { kind: "group", id: team.groupId },
        profileId: saved.profileId,
      })

      const teamChat = randomUUID()
      await owner.conversation.create({
        conversationId: teamChat,
        agent: agents.codex.kind,
        channelId: teamChannel.channelId,
      })
      await owner.team.setProfile(teamChat, saved.profileId)
      await replyTurn({
        client: owner,
        agent: agents.codex,
        conversationId: teamChat,
        prompt: `enterprise-smoke open ${seed}`,
        reply: `enterprise-smoke ready ${seed}`,
        abort,
      })

      const window = await people.owner.window()
      try {
        const page = window.page
        const channelItem = page
          .locator(".workspace-sidebar")
          .getByText(`${base} project`, { exact: true })
          .first()
        await channelItem.waitFor({ timeout: 30_000 })
        await channelItem.click()
        const row = page.locator(`[data-session-row="${teamChat}"]`).first()
        await row.waitFor({ timeout: 30_000 })
        await row.click()

        const firstPrompt = `enterprise-smoke first ${seed}`
        await agents.codex.queueTurn(SMOKE_TURN)
        const pane = page.locator("[data-pane-key][data-pane-focused]")
        const field = pane.locator("textarea").first()
        await field.waitFor({ timeout: 15_000 })
        await field.fill(firstPrompt)
        await pane.getByRole("button", { name: "Send", exact: true }).click({
          timeout: 10_000,
        })
        const firstStatus = await settleTurn(owner, teamChat, firstPrompt, abort)
        const firstView = await owner.conversation.read(teamChat)
        const firstTurn = firstView.messages.find((each) => each.userText === firstPrompt)
        assert.equal(firstStatus, "completed")
        assert.ok(firstTurn)
        const earlier = assertSmokeAnswer(
          parseSmokeAnswer(firstTurn.parts),
          provider.seen(),
          { account, execution: firstTurn.executionId },
        )

        const secondPrompt = `enterprise-smoke second ${seed}`
        await agents.codex.queueTurn(SMOKE_TURN)
        await owner.conversation.submit(
          owner.conversation.prepare(teamChat, secondPrompt),
        )
        assert.equal(await settleTurn(owner, teamChat, secondPrompt, abort), "completed")

        const secondView = await owner.conversation.read(teamChat)
        const secondTurn = secondView.messages.find(
          (each) => each.userText === secondPrompt,
        )
        assert.ok(secondTurn)
        const later = assertSmokeAnswer(
          parseSmokeAnswer(secondTurn.parts),
          provider.seen(),
          { account, execution: secondTurn.executionId },
        )
        assert.notEqual(
          later.token,
          earlier.token,
          "second turn gets its own distinct turn token",
        )

        const personalChannel = await owner.channels.create({
          requestId: `${base}-personal-channel`,
          name: `${base} moved project`,
          agent: agents.codex.kind,
          model,
          coordinator: false,
        })
        const movedChat = randomUUID()
        await owner.conversation.create({
          conversationId: movedChat,
          agent: agents.codex.kind,
          channelId: personalChannel.channelId,
        })
        await replyTurn({
          client: owner,
          agent: agents.codex,
          conversationId: movedChat,
          prompt: `enterprise-smoke personal ${seed}`,
          reply: `personal reply ${seed}`,
          abort,
        })

        await owner.channels.transfer({
          requestId: `${base}-move`,
          channelId: personalChannel.channelId,
          to: { kind: "group", id: team.groupId },
          profileId: saved.profileId,
        })

        const movedPrompt = `enterprise-smoke moved ${seed}`
        await agents.codex.queueTurn(SMOKE_TURN)
        await owner.conversation.submit(
          owner.conversation.prepare(movedChat, movedPrompt),
        )
        assert.equal(await settleTurn(owner, movedChat, movedPrompt, abort), "completed")

        const movedView = await waitFor(
          async () => {
            const view = await owner.conversation.read(movedChat)
            return view.messages.find((each) => each.userText === movedPrompt) ?? null
          },
          (found) => found !== null,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "moved chat turn to settle",
        )
        assert.ok(movedView)
        assertSmokeAnswer(parseSmokeAnswer(movedView.parts), provider.seen(), {
          account,
          execution: movedView.executionId,
        })
      } finally {
        await window.close()
      }
    })
  },
)
