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
} from "../../src/index.ts"
import { sendText } from "../../src/client-steps.ts"
import { openChat } from "../../turns/pages/chat.ts"
import { setOrgOpenAiKey, withModelProvider } from "../fake-model-probe.ts"
import { refusalCode, replyTurn, settleTurn } from "../group-turns.ts"
import { openTeams, selectTeam } from "../teams-window.ts"

const STEP_MS = 15_000
const KEPT = "gpt-5.6-terra"
const GONE = "gpt-5.6-sol"

export default story(
  {
    rule: "MACC-009",
    scenario: "a-key-that-lacks-a-model",
    needs: ["world.hosted", "people.window", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.hosted(),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    await withModelProvider(world, async (provider) => {
      const owner = await people.owner.client()
      const groups = await owner.organization.listGroups()
      const root = groups.items.find((each) => each.parentId === null)
      assert.ok(root, "the organization has a root group")
      await setOrgOpenAiKey(owner, root.groupId, `whole-${seed}`)

      const teamName = `team ${seed}`
      const team = await owner.organization.createGroup({
        ifRevision: groups.revision,
        parentId: root.groupId,
        name: teamName,
      })
      const { membershipId } = await owner.connection.get()
      assert.ok(membershipId)
      await owner.organization.addGroupMember({
        ifRevision: team.revision,
        groupId: team.groupId,
        membershipId,
      })
      const save = async (name: string, model: string) => {
        const { revision } = await owner.organization.listAgentProfiles({
          ownerId: team.groupId,
        })
        return owner.organization.saveAgentProfile({
          ifRevision: revision,
          ownerId: team.groupId,
          name,
          agent: "codex",
          model,
        })
      }
      const gone = await save("Gone", GONE)
      const kept = await save("Kept", KEPT)

      const { project } = await owner.projects.create({
        name: `project ${seed}`,
        agent: "codex",
        model: GONE,
        coordinator: false,
        owner: { kind: "group", id: team.groupId },
      })
      const sessionId = randomUUID()
      await owner.sessions.create({ sessionId, projectId: project.projectId })
      await owner.sessions.setProfile({ sessionId, profileId: gone.profileId })
      await replyTurn({
        client: owner,
        agent: agents.codex,
        conversationId: sessionId,
        prompt: "while the key has it",
        reply: "answered",
        abort,
      })

      const saved = async (text: string) =>
        (await owner.sessions.get({ sessionId })).messages.some(
          (message) => message.userText === text,
        )
      const { page, errors } = await people.owner.window("chromium")
      await advancedMode(page, abort)
      await closeSettings(page, abort)
      await page
        .getByText(project.name, { exact: true })
        .first()
        .click({ timeout: STEP_MS })
      const dock = await openChat(page, sessionId)
      const field = dock.locator("[data-composer-field]")
      await dock
        .getByRole("button", { name: "Profile: Gone" })
        .waitFor({ timeout: STEP_MS })

      provider.lists("small", [`${KEPT}-2026-04-23`, "text-embedding-3-small"])
      const keys = await owner.account.listModelKeys({ groupId: team.groupId })
      await owner.account.setModelKey({
        ifRevision: keys.revision,
        groupId: team.groupId,
        provider: "openai",
        apiKey: provider.key("small"),
      })

      const text = "sent from the window"
      await field.fill(text)
      await dock.getByRole("button", { name: "Send" }).click({ timeout: STEP_MS })
      const choice = page.locator(`[data-profile="${kept.profileId}"]`)
      await choice.waitFor({ timeout: STEP_MS })
      assert.equal(
        (
          await page.locator("[data-unsent] .workspace-unsent-why").first().textContent()
        )?.trim(),
        "Model not available",
      )
      await page
        .locator(`[data-profile="${gone.profileId}"]`)
        .waitFor({ state: "detached", timeout: STEP_MS })
      assert.equal(await saved(text), false)

      await agents.codex.queueTurn({
        steps: [{ do: "text", chunks: ["answered on the kept model"] }, { do: "end" }],
      })
      await choice.click({ timeout: STEP_MS })
      await waitFor(
        () => saved(text),
        (found) => found,
        AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)]),
        "the message to go out once another profile is picked",
      )
      assert.equal(await settleTurn(owner, sessionId, text, abort), "completed")
      assert.equal(
        (await owner.sessions.get({ sessionId })).runtime?.model,
        KEPT,
        "the chat moved to the picked profile's model",
      )
      const offered = async (where: { sessionId: string } | { projectId: string }) =>
        (await owner.organization.listAgentProfiles(where)).items.map(({ name }) => name)
      assert.deepEqual(await offered({ sessionId }), ["Kept"])
      assert.deepEqual(await offered({ projectId: project.projectId }), ["Kept"])
      const editable = await owner.organization.listAgentProfiles({
        ownerId: team.groupId,
      })
      assert.deepEqual(editable.items.map(({ name }) => name).sort(), ["Gone", "Kept"])
      assert.deepEqual(
        editable.models?.map(({ modelId }) => modelId),
        [KEPT],
      )
      assert.equal(await refusalCode(save("Another", GONE)), "profile_model_unknown")

      await owner.sessions.setProfile({ sessionId, profileId: gone.profileId })
      const refused = "on a model the key lacks"
      assert.equal(
        await refusalCode(sendText(owner, sessionId, refused)),
        "model_not_offered_by_provider",
      )
      assert.equal(await saved(refused), false, "a refused message saves no turn")

      await openTeams(page, abort)
      await selectTeam(page, teamName)
      const row = page.locator(`[data-profile-row="${gone.profileId}"]`)
      await row.locator("[data-model-missing]").waitFor({ timeout: STEP_MS })
      assert.equal(
        await page
          .locator(`[data-profile-row="${kept.profileId}"] [data-model-missing]`)
          .count(),
        0,
      )
      await row.getByRole("button", { name: "Actions for Gone" }).click()
      await page.getByRole("menuitem", { name: "Edit" }).click({ timeout: STEP_MS })
      const sheet = page.getByRole("dialog", { name: "Edit profile" })
      await sheet.waitFor({ timeout: STEP_MS })
      assert.equal(
        await sheet.getByRole("button", { name: "Save", exact: true }).isDisabled(),
        true,
        "a profile whose model is gone needs another model before it is saved",
      )
      await sheet.locator(".teams-profile-model").click({ timeout: STEP_MS })
      const choices = page.locator('[data-slot="model-level-picker-row-label"]')
      await choices.first().waitFor({ timeout: STEP_MS })
      assert.equal(await choices.count(), 1, "the editor offers only the key's model")
      await waitFor(
        () => sheet.evaluate((element) => getComputedStyle(element).pointerEvents),
        (events) => events === "none",
        abort,
        "the profile editor to be under the model picker",
      )
      await page.keyboard.press("Escape")
      await choices.first().waitFor({ state: "detached", timeout: STEP_MS })
      await sheet.getByRole("button", { name: "Cancel" }).click({ timeout: STEP_MS })
      assert.deepEqual(errors(), [])
    })
  },
)
