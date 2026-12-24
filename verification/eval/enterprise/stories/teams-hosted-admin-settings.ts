import assert from "node:assert/strict"
import { advancedMode, gateway, mock, person, story, waitFor } from "../../src/index.ts"
import { deleteSelectedTeam, openTeams, teamsUi } from "../teams-window.ts"

export default story(
  {
    rule: "GROUP-010",
    scenario: "hosted-admin-manages-teams-in-window",
    needs: [
      "world.hosted",
      "people.many",
      "people.window",
      "world.window.chromium",
      "agent.mock",
    ],
    world: {
      gateway: gateway.hosted(),
      people: {
        owner: person({ role: "owner" }),
        ada: person({ role: "admin" }),
        bea: person(),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ people, seed, abort }) => {
    const ada = await people.ada.client()
    const bea = await people.bea.client()
    const before = await ada.calls.organization.listGroups()
    const teamName = `hosted-admin-team-${seed}`

    const window = await people.ada.window("chromium")
    const { page } = window
    try {
      assert.deepEqual(
        window.errors(),
        [],
        "opening a hosted non-owner admin window leaves no page error",
      )
      await advancedMode(page, abort)
      await openTeams(page, abort)
      await page.locator(teamsUi.list).getByRole("button", { name: "New team…" }).click()

      const rename = page.getByRole("textbox", { name: "Team name" })
      await rename.waitFor({ timeout: 10_000 })
      await rename.fill(teamName)
      await rename.press("Enter")

      const team = await waitFor(
        async () =>
          (await ada.calls.organization.listGroups()).groups.find(
            (each) => each.name === teamName,
          ),
        (found) => found !== undefined,
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        `hosted team ${teamName} in groups.list`,
      )
      assert.ok(team)
      await page
        .locator(teamsUi.title, { hasText: teamName })
        .waitFor({ timeout: 10_000 })

      const beaOffered = async () =>
        (await bea.calls.organization.listOwners()).owners.some(
          (each) => each.owner.id === team.id,
        )
      assert.equal(await beaOffered(), false)

      await page.getByRole("button", { name: "Add people" }).click({ timeout: 10_000 })
      const adding = page.getByRole("dialog", { name: `Add people to ${teamName}` })
      await adding.waitFor({ timeout: 10_000 })
      await adding.getByRole("checkbox", { name: /bea/i }).check({ timeout: 10_000 })
      await adding.getByRole("button", { name: "Add", exact: true }).click()
      await adding.waitFor({ state: "detached", timeout: 10_000 })
      await waitFor(
        beaOffered,
        (offered) => offered,
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        "bea to be offered the team after hosted admin adds her",
      )

      const beaRow = page.locator(teamsUi.item, { hasText: /bea/i }).first()
      await beaRow.waitFor({ timeout: 10_000 })
      await beaRow
        .getByRole("button", { name: /^Actions for / })
        .click({ timeout: 10_000 })
      await page
        .getByRole("menuitem", { name: "Remove from team" })
        .click({ timeout: 10_000 })
      await waitFor(
        async () => !(await beaOffered()),
        (removed) => removed,
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        "bea to lose the team offer after hosted admin removes her",
      )
      await beaRow.waitFor({ state: "detached", timeout: 10_000 })

      await deleteSelectedTeam(page)
      await waitFor(
        async () =>
          !(await ada.calls.organization.listGroups()).groups.some(
            (each) => each.id === team.id,
          ),
        (gone) => gone,
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        "hosted admin to delete the empty team",
      )
      const after = await ada.calls.organization.listGroups()
      assert.deepEqual(
        after.groups.map((each) => each.id).sort(),
        before.groups.map((each) => each.id).sort(),
      )
    } finally {
      await window.close()
    }
  },
)
