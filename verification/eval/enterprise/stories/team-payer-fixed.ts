import assert from "node:assert/strict"
import type { Page } from "playwright"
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

const UI_TIMEOUT_MS = 15_000
const LIST_TIMEOUT_MS = 30_000

const escapeRegex = (value: string) => value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")

async function createTeamProjectInWindow(
  page: Page,
  projectName: string,
  teamName: string,
): Promise<void> {
  const head = page.locator(".workspace-sidebar .workspace-section-head").first()
  await head.hover({ timeout: 10_000 })
  await head.locator(".workspace-section-add").click({ timeout: 10_000 })
  const flow = page.locator(".new-channel")
  await page.locator('.new-channel-field[data-step="name"]').waitFor({ timeout: 10_000 })
  await page.locator('.new-channel-field[data-step="name"]').fill(projectName)
  await page.keyboard.press("Enter")

  await flow.locator('.new-channel-asked[data-step="owner"]').waitFor({ timeout: 10_000 })
  await flow
    .getByRole("radio", { name: new RegExp(`^${escapeRegex(teamName)}`) })
    .click({ timeout: 10_000 })

  const nextAfterOwner = flow.locator(
    '.new-channel-asked[data-step="folder"], .new-channel-asked[data-step="coordinator"]',
  )
  await nextAfterOwner.waitFor({ timeout: 10_000 })
  if ((await nextAfterOwner.getAttribute("data-step")) === "folder") {
    await flow.getByRole("button", { name: "Make one for me" }).click({ timeout: 10_000 })
    await flow
      .locator('.new-channel-asked[data-step="coordinator"]')
      .waitFor({ timeout: 10_000 })
  }
  await flow.locator(".new-channel-placement").focus()
  await page.keyboard.press("Enter")

  await flow
    .locator('.new-channel-asked[data-step="issues"]')
    .waitFor({ timeout: 10_000 })
  await flow.locator(".new-channel-placement:has([data-new-channel-issues])").focus()
  await page.keyboard.press("Enter")

  await flow.locator('.new-channel-asked[data-step="model"]').waitFor({ timeout: 10_000 })
  await page.keyboard.press("Enter")

  await flow.locator('.new-channel-asked[data-step="notes"]').waitFor({ timeout: 10_000 })
  await page.keyboard.press("Enter")

  await flow.getByRole("button", { name: /^Create channel/ }).click({ timeout: 10_000 })
}

async function waitConversationForPrompt(
  client: PersonClient,
  channelId: string,
  userText: string,
  abort: AbortSignal,
): Promise<string> {
  const found = await waitFor(
    async () => {
      const listed = await client.conversation.list({})
      for (const each of listed.conversations) {
        if (each.channelId !== channelId) continue
        const view = await client.conversation.read(each.conversationId).catch(() => null)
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

      const agentInfo = (await admin.agents.list()).agents.find(
        (each) => each.agent === agents.codex.kind,
      )
      assert.ok(agentInfo?.defaultModel, "gateway offers codex with a default model")
      const defaultModel = agentInfo.defaultModel
      const otherModel = agentInfo.models.find((each) => each.modelId !== defaultModel)
      assert.ok(otherModel, `codex offers a second model beside ${defaultModel}`)

      const listed = await admin.groups.list()
      const root = listed.groups.find((each) => each.parentId === null)
      assert.ok(root, "organization has a root group")
      await setOrgOpenAiKey(admin, root.id, `${base}-org-key`)

      const teamName = `${base} team`
      const team = await admin.groups.create(
        (await admin.groups.list()).revision,
        root.id,
        teamName,
      )
      const session = await admin.auth.session()
      assert.ok(session.membershipId, "owner has a membership id")
      await admin.groups.addMember(
        (await admin.groups.list()).revision,
        team.groupId,
        session.membershipId,
      )

      const { revision: profileRev } = await admin.team.profiles(team.groupId)
      const saved = await admin.team.saveProfile(profileRev, {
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
            (await admin.channels.list()).channels.find(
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

        const fallbackView = await admin.conversation.read(conversationId)
        assert.equal(
          fallbackView.runtime?.model,
          otherModel.modelId,
          "team chat runs its turn on its profile's model",
        )
        const windowSession = await (await people.owner.app()).auth.session()
        const firstFacts = fallbackView.messages.find(
          (each) => each.userText === firstPrompt,
        )?.turnFacts
        assert.equal(firstFacts?.initiatorId, windowSession.principalId)
        assert.equal(firstFacts?.owningGroupId, team.groupId)
        assert.equal(firstFacts?.payerKind, "organization")
        assert.equal(firstFacts?.payerId, root.id)
        assert.equal(firstFacts?.payerFallback, true)
        assert.equal(firstFacts?.profileId, saved.profileId)

        const teamAccount = await admin.modelAccounts.get(team.groupId)
        await admin.modelAccounts.setKey(
          `${base}-team-key`,
          teamAccount.revision,
          team.groupId,
          "openai",
          provider.key(`${base}-team`),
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

        const keyedView = await admin.conversation.read(conversationId)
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
          await refusalCode(admin.conversation.setModel(conversationId, defaultModel)),
          "profile_not_usable",
          "changing a team chat's model directly is refused profile_not_usable",
        )

        const teamAfter = await admin.modelAccounts.get(team.groupId)
        await admin.modelAccounts.clearKey(
          `${base}-team-clear`,
          teamAfter.revision,
          team.groupId,
          "openai",
        )
        const rootAfter = await admin.modelAccounts.get(root.id)
        await admin.modelAccounts.clearKey(
          `${base}-root-clear`,
          rootAfter.revision,
          root.id,
          "openai",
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
        const afterMissing = await admin.conversation.read(conversationId)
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
