import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, person, story, waitFor } from "../../src/index.ts"
import { assertSmokeAnswer, parseSmokeAnswer, smokeTurn } from "../egress-smoke.ts"
import { setOrgOpenAiKey, withModelProvider } from "../fake-model-probe.ts"
import { defaultModelOf, replyTurn, settleTurn } from "../group-turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const SAID_SMOKE = "Enterprise smoke answered: "
const SMOKE_TURN = smokeTurn(SAID_SMOKE)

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

      const teamChannel = (
        await owner.calls.projects.create(
          {
            name: `${base} project`,
            agent: agents.codex.kind,
            model,
            coordinator: false,
          },
          { requestId: `${base}-team-channel` },
        )
      ).channel
      await owner.calls.organization.setOwner(
        {
          channelId: teamChannel.channelId,
          to: { kind: "group", id: team.groupId },
          profileId: saved.profileId,
        },
        { requestId: `${base}-team-transfer` },
      )

      const teamChat = randomUUID()
      await newChat(owner, {
        conversationId: teamChat,
        agent: agents.codex.kind,
        channelId: teamChannel.channelId,
      })
      await owner.calls.sessions.setProfile({
        conversationId: teamChat,
        profileId: saved.profileId,
      })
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
        const firstView = await owner.calls.sessions.get({ conversationId: teamChat })
        const firstTurn = firstView.messages.find((each) => each.userText === firstPrompt)
        assert.equal(firstStatus, "completed")
        assert.ok(firstTurn)
        const earlier = assertSmokeAnswer(
          parseSmokeAnswer(SAID_SMOKE, firstTurn.parts),
          provider.seen(),
          { account, execution: firstTurn.executionId },
        )

        const secondPrompt = `enterprise-smoke second ${seed}`
        await agents.codex.queueTurn(SMOKE_TURN)
        await sendText(owner, teamChat, secondPrompt)
        assert.equal(await settleTurn(owner, teamChat, secondPrompt, abort), "completed")

        const secondView = await owner.calls.sessions.get({ conversationId: teamChat })
        const secondTurn = secondView.messages.find(
          (each) => each.userText === secondPrompt,
        )
        assert.ok(secondTurn)
        const later = assertSmokeAnswer(
          parseSmokeAnswer(SAID_SMOKE, secondTurn.parts),
          provider.seen(),
          { account, execution: secondTurn.executionId },
        )
        assert.notEqual(
          later.token,
          earlier.token,
          "second turn gets its own distinct turn token",
        )

        const personalChannel = (
          await owner.calls.projects.create(
            {
              name: `${base} moved project`,
              agent: agents.codex.kind,
              model,
              coordinator: false,
            },
            { requestId: `${base}-personal-channel` },
          )
        ).channel
        const movedChat = randomUUID()
        await newChat(owner, {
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

        await owner.calls.organization.setOwner(
          {
            channelId: personalChannel.channelId,
            to: { kind: "group", id: team.groupId },
            profileId: saved.profileId,
          },
          { requestId: `${base}-move` },
        )

        const movedPrompt = `enterprise-smoke moved ${seed}`
        await agents.codex.queueTurn(SMOKE_TURN)
        await sendText(owner, movedChat, movedPrompt)
        assert.equal(await settleTurn(owner, movedChat, movedPrompt, abort), "completed")

        const movedView = await waitFor(
          async () => {
            const view = await owner.calls.sessions.get({ conversationId: movedChat })
            return view.messages.find((each) => each.userText === movedPrompt) ?? null
          },
          (found) => found !== null,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "moved chat turn to settle",
        )
        assert.ok(movedView)
        assertSmokeAnswer(
          parseSmokeAnswer(SAID_SMOKE, movedView.parts),
          provider.seen(),
          {
            account,
            execution: movedView.executionId,
          },
        )
      } finally {
        await window.close()
      }
    })
  },
)
