import assert from "node:assert/strict"
import {
  advancedMode,
  gateway,
  mock,
  settingsPanel,
  story,
  waitFor,
} from "../../src/index.ts"
import { teamChannel } from "../team-work.ts"

const STEP_MS = 30_000
const TEXT = "a message no key pays for"

export default story(
  {
    rule: "MACC-006",
    scenario: "no-key-says-where-to-add-one",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, agents, seed, abort }) => {
    const owner = await people.owner.app()
    const groups = await owner.calls.organization.listGroups()
    const root = groups.groups.find((group) => group.parentId === null)
    assert.ok(root, "the organization's groups have a root")
    await teamChannel(owner, agents.codex, root.id, `keys-${seed}`)
    const model = (await owner.calls.agents.list()).agents.find(
      (each) => each.agent === "codex",
    )?.defaultModel
    assert.ok(model)
    const { revision } = await owner.calls.organization.listAgentProfiles({
      ownerId: root.id,
    })
    const profile = await owner.calls.organization.saveAgentProfile({
      revision,
      ownerId: root.id,
      name: "Default",
      agent: "codex",
      model,
      approvalMode: "ask",
    })
    assert.ok(profile.profileId)
    assert.deepEqual(
      (await owner.calls.account.listModelKeys({ groupId: root.id })).keys,
      [],
    )

    const { page, errors } = await people.owner.window("chromium")
    await advancedMode(page, abort)
    await page
      .getByRole("button", { name: "Back to nessa Studio" })
      .first()
      .click({ timeout: STEP_MS })
    await page.getByText("team work", { exact: true }).first().click({
      timeout: STEP_MS,
    })
    await page
      .getByRole("button", { name: "New Chat" })
      .first()
      .click({ timeout: STEP_MS })
    const home = page.locator("[data-pane-key][data-pane-focused] .workspace-pane-home")
    const field = home.getByRole("textbox", { name: "Message" })
    await field.waitFor({ state: "visible", timeout: STEP_MS })
    await field.fill(TEXT)
    await home.getByRole("button", { name: "Send" }).click({ timeout: STEP_MS })

    const unsent = page.locator("[data-pane-focused] [data-unsent]").first()
    await unsent.waitFor({ state: "visible", timeout: STEP_MS })
    assert.equal(
      (await unsent.locator(".workspace-unsent-why").textContent())?.trim(),
      "No model key",
    )
    for (const row of (await owner.calls.sessions.list()).conversations) {
      const read = await owner.calls.sessions.get({ conversationId: row.conversationId })
      assert.ok(
        !read.messages.some((message) => message.userText === TEXT),
        "a message no key pays for is never saved as a turn",
      )
    }

    await unsent.locator("[data-unsent-model-keys]").click({ timeout: STEP_MS })
    const settings = page.locator(settingsPanel)
    await settings
      .locator(".teams-list")
      .getByRole("button", { name: root.name })
      .first()
      .click({ timeout: STEP_MS })
    const row = settings.locator('[data-model-keys] [data-model-key="openai"]')
    const shown = await waitFor(
      async () => ({
        listed: await row.count(),
        held: await row.getAttribute("data-key-held").catch(() => null),
      }),
      (seen) => seen.listed === 1,
      abort,
      "the organization's OpenAI key row",
    )
    assert.equal(shown.held, null, "the organization holds no OpenAI key")
    await row.getByRole("button", { name: "Add the OpenAI key" }).click()
    await page
      .locator('[data-model-key-sheet="openai"]')
      .waitFor({ state: "visible", timeout: STEP_MS })
    assert.deepEqual(errors(), [])
  },
)
