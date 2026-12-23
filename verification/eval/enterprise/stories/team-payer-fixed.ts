import assert from "node:assert/strict"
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
import { setOrgOpenAiKey, withModelProvider } from "../fake-model-probe.ts"
import { refusalCode, settleTurn } from "../group-turns.ts"
import { createTeamProjectInWindow } from "../teams-window.ts"
import { everyProject } from "../../src/client-steps.ts"

const UI_TIMEOUT_MS = 15_000
const LIST_TIMEOUT_MS = 30_000

async function waitConversationForPrompt(
  client: PersonClient,
  channelId: string,
  userText: string,
  abort: AbortSignal,
): Promise<string> {
  const found = await waitFor(
    async () => {
      const listed = await client.calls.sessions.list()
      for (const each of listed.conversations) {
        if (each.channelId !== channelId) continue
        const view = await client.calls.sessions
          .get({ conversationId: each.conversationId })
          .catch(() => null)
        if (view?.messages.some((message) => message.userText === userText)) {
          return each.conversationId
        }
      }
      return undefined
    },
    (id) => id !== undefined,
    AbortSignal.any([abort, AbortSignal.timeout(LIST_TIMEOUT_MS)]),
    `conversation containing ${JSON.stringify(userText)} in ${channelId}`,
  )
  assert.ok(found)
  return found
}

export default story(
  {
    rule: "TTURN-004",
    scenario: "a-team-turn-shows-the-facts-its-record-fixed",
    needs: ["world.local", "people.window", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: {
        owner: person({ role: "owner" }),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    await withModelProvider(world, async (provider) => {
      const admin = await people.owner.client()
      const base = `pf-${seed}`

      const agentInfo = (await admin.calls.agents.list()).agents.find(
        (each) => each.agent === agents.codex.kind,
      )
      assert.ok(agentInfo?.defaultModel, "gateway offers codex with a default model")
      const defaultModel = agentInfo.defaultModel
      const otherModel = agentInfo.models.find((each) => each.modelId !== defaultModel)
      assert.ok(otherModel, `codex offers a second model beside ${defaultModel}`)

      const listed = await admin.calls.organization.listGroups()
      const root = listed.groups.find((each) => each.parentId === null)
      assert.ok(root, "organization has a root group")
      await setOrgOpenAiKey(admin, root.id, `${base}-org-key`)

      const teamName = `${base} team`
      const team = await admin.calls.organization.createGroup({
        revision: (await admin.calls.organization.listGroups()).revision,
        parentId: root.id,
        name: teamName,
      })
      const session = await admin.calls.connection.get()
      assert.ok(session.membershipId, "owner has a membership id")
      await admin.calls.organization.addGroupMember({
        revision: (await admin.calls.organization.listGroups()).revision,
        groupId: team.groupId,
        membershipId: session.membershipId,
      })

      const { revision: profileRev } = await admin.calls.organization.listAgentProfiles({
        ownerId: team.groupId,
      })
      const saved = await admin.calls.organization.saveAgentProfile({
        revision: profileRev,
        ownerId: team.groupId,
        name: `${base} profile`,
        agent: "codex",
        model: otherModel.modelId,
      })

      const window = await people.owner.window("chromium")
      const { page } = window
      try {
        await advancedMode(page, abort)
        await closeSettings(page, abort)
        const projectName = `${base} project`
        await createTeamProjectInWindow(page, projectName, teamName)
        const channel = await waitFor(
          async () =>
            (await everyProject(admin)).channels.find(
              (each) => each.name === projectName,
            ),
          (found) => found !== undefined,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          `team project ${projectName} in channels.list`,
        )
        assert.ok(channel)

        const home = page.locator(
          "[data-pane-key][data-pane-focused] .workspace-pane-home",
        )
        const field = home.locator('textarea[aria-label="Message"]')
        const sendButton = home.getByRole("button", { name: "Send" })
        await field.waitFor({ timeout: UI_TIMEOUT_MS })

        const firstPrompt = `fallback turn ${seed}`
        await agents.codex.queueTurn({
          steps: [{ do: "text", chunks: [`fallback reply ${seed}`] }, { do: "end" }],
        })
        await field.fill(firstPrompt)
        await sendButton.click({ timeout: 10_000 })
        const conversationId = await waitConversationForPrompt(
          admin,
          channel.channelId,
          firstPrompt,
          abort,
        )
        assert.equal(
          await settleTurn(admin, conversationId, firstPrompt, abort),
          "completed",
          "fallback turn completes",
        )

        const fallbackView = await admin.calls.sessions.get({ conversationId })
        assert.equal(
          fallbackView.runtime?.model,
          otherModel.modelId,
          "team chat runs its turn on its profile's model",
        )
        const windowSession = await (await people.owner.app()).calls.connection.get()
        const firstFacts = fallbackView.messages.find(
          (each) => each.userText === firstPrompt,
        )?.turnFacts
        assert.equal(firstFacts?.initiatorId, windowSession.principalId)
        assert.equal(firstFacts?.owningGroupId, team.groupId)
        assert.equal(firstFacts?.payerKind, "organization")
        assert.equal(firstFacts?.payerId, root.id)
        assert.equal(firstFacts?.payerFallback, true)
        assert.equal(firstFacts?.profileId, saved.profileId)

        const teamAccount = await admin.calls.account.listModelKeys({
          groupId: team.groupId,
        })
        await admin.calls.account.setModelKey(
          {
            revision: teamAccount.revision,
            groupId: team.groupId,
            provider: "openai",
            apiKey: provider.key(`${base}-team`),
          },
          { requestId: `${base}-team-key` },
        )

        const dock = page.locator("[data-pane-key][data-pane-focused]")
        const secondPrompt = `team key turn ${seed}`
        await agents.codex.queueTurn({
          steps: [{ do: "text", chunks: [`team reply ${seed}`] }, { do: "end" }],
        })
        await dock.locator('textarea[aria-label="Message"]').fill(secondPrompt)
        await dock.getByRole("button", { name: "Send" }).click({ timeout: 10_000 })
        assert.equal(
          await settleTurn(admin, conversationId, secondPrompt, abort),
          "completed",
          "team-paid turn completes",
        )

        const keyedView = await admin.calls.sessions.get({ conversationId })
        const secondFacts = keyedView.messages.find(
          (each) => each.userText === secondPrompt,
        )?.turnFacts
        assert.equal(secondFacts?.payerKind, "team")
        assert.equal(secondFacts?.payerId, team.groupId)
        assert.equal(secondFacts?.payerFallback, false)
        assert.equal(secondFacts?.profileId, saved.profileId)

        const earlierFacts = keyedView.messages.find(
          (each) => each.userText === firstPrompt,
        )?.turnFacts
        assert.equal(earlierFacts?.payerKind, "organization")
        assert.equal(earlierFacts?.payerId, root.id)
        assert.equal(earlierFacts?.payerFallback, true)

        assert.equal(
          await refusalCode(
            admin.calls.sessions.setModel({ conversationId, model: defaultModel }),
          ),
          "profile_not_usable",
          "changing a team chat's model directly is refused profile_not_usable",
        )

        const teamAfter = await admin.calls.account.listModelKeys({
          groupId: team.groupId,
        })
        await admin.calls.account.deleteModelKey(
          { revision: teamAfter.revision, groupId: team.groupId, provider: "openai" },
          { requestId: `${base}-team-clear` },
        )
        const rootAfter = await admin.calls.account.listModelKeys({ groupId: root.id })
        await admin.calls.account.deleteModelKey(
          { revision: rootAfter.revision, groupId: root.id, provider: "openai" },
          { requestId: `${base}-root-clear` },
        )

        const missingPrompt = `no key turn ${seed}`
        await dock.locator('textarea[aria-label="Message"]').fill(missingPrompt)
        await dock.getByRole("button", { name: "Send" }).click({ timeout: 10_000 })
        await waitFor(
          async () => (await dock.locator("[data-unsent].workspace-unsent").count()) > 0,
          (shown) => shown,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "unsent row to appear when no model key exists",
        )
        const afterMissing = await admin.calls.sessions.get({ conversationId })
        assert.ok(
          !afterMissing.messages.some((each) => each.userText === missingPrompt),
          "a message with no model key anywhere is never saved as a turn",
        )
      } finally {
        await window.close()
      }
    })
  },
)
