import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  QUOKKA,
  publishCatalogAgents,
  standInProgram,
} from "../../turns/catalog-agents.ts"
import { dialog, openAgentsTab, row, rowLabel } from "../pages/agents-tab.ts"

export default story(
  {
    rule: "AGENT-042",
    scenario: "registry-enable-from-settings",
    needs: ["world.local", "catalog.agents", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    await standInProgram(world.controlDir, QUOKKA)
    publishCatalogAgents(world.controlDir, [
      { name: QUOKKA, program: QUOKKA, arguments: ["acp"] },
    ])
    const owner = await people.owner.app()
    const described = async () =>
      (await owner.calls.agents.listDetails()).agents.find(
        (agent) => agent.name === QUOKKA,
      )

    const { page } = await people.owner.window("chromium")
    await openAgentsTab(page, abort)
    await waitFor(
      () => rowLabel(page, QUOKKA).catch(() => ""),
      (label) => label === "Not enabled",
      abort,
      "the catalog's quokka to show as not enabled",
    )
    await row(page, QUOKKA).click()
    await waitFor(
      () => dialog(page).innerText(),
      (text) => text.includes("quokka acp"),
      abort,
      "the dialog to show the command quokka starts with",
    )

    publishCatalogAgents(world.controlDir, [
      { name: QUOKKA, program: QUOKKA, arguments: ["serve"] },
    ])
    await waitFor(
      () => dialog(page).innerText(),
      (text) => text.includes("quokka serve"),
      abort,
      "the open dialog to show the catalog's new command",
    )
    const shown = await described()
    assert.deepEqual(shown?.launch?.arguments, ["serve"])

    await dialog(page).getByRole("button", { name: "Enable", exact: true }).click()
    await waitFor(
      () => dialog(page).count(),
      (open) => open === 0,
      abort,
      "the dialog to close once the window sees quokka enabled",
    )
    const enabled = await described()
    assert.equal(enabled?.enabled, true, "the gateway enabled quokka")
    assert.equal(
      enabled?.launch?.launchDigest,
      shown?.launch?.launchDigest,
      "the launch the dialog showed is the one enabled",
    )
    assert.notEqual(await rowLabel(page, QUOKKA), "Not enabled")
    assert.ok((await row(page, QUOKKA).innerText()).includes("From the catalog"))

    await row(page, QUOKKA).click()
    await dialog(page)
      .getByRole("button", { name: /^Turn off Quokka/ })
      .click()
    await waitFor(
      () => rowLabel(page, QUOKKA).catch(() => ""),
      (label) => label === "Not enabled",
      abort,
      "quokka to show as not enabled again",
    )
    assert.equal((await described())?.enabled, false, "the gateway turned quokka off")
  },
)
