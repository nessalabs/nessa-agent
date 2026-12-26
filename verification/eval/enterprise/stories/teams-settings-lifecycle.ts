import assert from "node:assert/strict"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  openSettings,
  person,
  story,
  waitFor,
} from "../../src/index.ts"
import { openNewProject } from "../../desktop/pages/new-project.ts"
import {
  createTeamProjectInWindow,
  deleteSelectedTeam,
  openTeams,
  selectTeam,
  teamsUi,
} from "../teams-window.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "GROUP-010",
    scenario: "teams-settings-manages-team-and-work",
    needs: ["world.hosted", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.hosted(),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ people, seed, abort }) => {
    const admin = await people.owner.client()
    const panel = await people.owner.app()
    const before = await admin.organization.listGroups()
    const root = before.items.find((each) => each.parentId === null)
    assert.ok(root, "the organization has a root group")

    const teamName = `eval-team-${seed}`
    const projectName = `eval-team-proj-${seed}`
    const window = await people.owner.window("chromium")
    const { page } = window
    try {
      await advancedMode(page, abort)
      await openTeams(page, abort)
      assert.equal(
        await page.locator(teamsUi.list).getByText(root.name, { exact: true }).count(),
        0,
        "the organization itself is not listed as a team",
      )
      await page.locator(teamsUi.list).getByRole("button", { name: "New team…" }).click()

      const rename = page.getByRole("textbox", { name: "Team name" })
      await rename.waitFor({ timeout: 10_000 })
      assert.ok(
        await rename.evaluate((input) => document.activeElement === input),
        "a new team opens with its name ready to type",
      )
      await rename.fill(teamName)
      await rename.press("Enter")

      const team = await waitFor(
        async () =>
          (await admin.organization.listGroups()).items.find(
            (each) => each.name === teamName,
          ),
        (found) => found !== undefined,
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        `team ${teamName} in the gateway's groups`,
      )
      assert.ok(team)
      await page
        .locator(teamsUi.title, { hasText: teamName })
        .waitFor({ timeout: 10_000 })
      await closeSettings(page, abort)

      const flow = await openNewProject(page, 10_000)
      await flow.getByRole("textbox", { name: "Name" }).fill(`outside-check-${seed}`)
      const outsideOffers = await waitFor(
        () => flow.locator('[role="radio"]').allTextContents(),
        (offers) => offers.length > 1,
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        "New project owner choices",
      )
      assert.ok(
        !outsideOffers.some((each) => each.includes(teamName)),
        "New project does not offer a team before the person is in it",
      )
      assert.ok(
        outsideOffers.some((each) => each.includes(root.name)),
        "New project offers the organization",
      )
      await page.keyboard.press("Escape")
      await flow.waitFor({ state: "detached", timeout: 10_000 })

      await openTeams(page, abort)
      await selectTeam(page, teamName)
      const inTeam = async () =>
        (await panel.organization.listOwners()).items.some(
          (each) => each.owner.id === team.groupId,
        )
      await page.getByRole("button", { name: "Add people" }).click({ timeout: 10_000 })
      const adding = page.getByRole("dialog", { name: `Add people to ${teamName}` })
      await adding.waitFor({ timeout: 10_000 })
      await adding.getByRole("checkbox", { name: /\(you\)$/ }).check({ timeout: 10_000 })
      await adding.getByRole("button", { name: "Add", exact: true }).click()
      await adding.waitFor({ state: "detached", timeout: 10_000 })
      await waitFor(
        inTeam,
        (offered) => offered,
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        "Add people to put the person in the team",
      )

      const youRow = page.locator(teamsUi.item, { hasText: "(you)" }).first()
      await youRow.waitFor({ timeout: 10_000 })

      const originalName = (
        await admin.organization.listGroupMembers({ groupId: team.groupId })
      ).items[0]?.displayName
      assert.ok(originalName, "the added member has a display name in the registry")
      const renamedTo = `${originalName.slice(0, 40)} ${teamName.slice(-6)}`
      for (const [from, to, where] of [
        [originalName, renamedTo, "Teams"],
        [renamedTo, originalName, "People"],
      ] as const) {
        if (where === "People") await openSettings(page, abort, "People")
        await youRow
          .getByRole("button", { name: `Actions for ${from}` })
          .click({ timeout: 10_000 })
        await page.getByRole("menuitem", { name: "Rename" }).click({ timeout: 10_000 })
        const field = page.getByRole("textbox", { name: "Person's name" })
        await field.waitFor({ timeout: 10_000 })
        assert.equal(await field.inputValue(), from)
        await field.fill(to)
        await field.press("Enter")
        await waitFor(
          async () =>
            (await admin.organization.listGroupMembers({ groupId: team.groupId }))
              .items[0]?.displayName,
          (name) => name === to,
          AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
          `registry display name to become ${to}`,
        )
        await waitFor(
          async () => (await youRow.textContent()) ?? "",
          (text) => text.includes(to),
          AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
          `the row in ${where} to display ${to}`,
        )
      }
      await closeSettings(page, abort)

      await createTeamProjectInWindow(page, projectName, teamName)
      const made = await waitFor(
        async () =>
          (await everyProject(panel)).channels.find((each) => each.name === projectName),
        (found) => found !== undefined,
        AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
        `project ${projectName} in channels.list`,
      )
      assert.ok(made)
      assert.deepEqual(made.owner, { kind: "group", id: team.groupId })

      await page
        .locator(".workspace-sidebar nav")
        .getByText(projectName, { exact: true })
        .first()
        .hover({ timeout: 30_000 })
      await page
        .locator(`[data-channel-settings-open="${made.projectId}"]`)
        .click({ timeout: 10_000 })
      const sheet = page.locator("[data-channel-settings]")
      await sheet.locator('[data-channel-settings-tab="access"]').click({
        timeout: 10_000,
      })
      await sheet
        .locator(`[data-project-access="${made.projectId}"]`)
        .waitFor({ timeout: 10_000 })
      await waitFor(
        () => sheet.locator(".teams-owner-name").textContent(),
        (text) => text === teamName,
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        `project Access to name ${teamName}`,
      )
      await waitFor(
        () => sheet.locator(".teams-section .teams-row-name").allTextContents(),
        (rows) => rows.some((each) => each.endsWith("(you)")),
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        "project Access to list (you) among who can use it",
      )
      await page.keyboard.press("Escape")
      await sheet.waitFor({ state: "detached", timeout: 10_000 })

      await openTeams(page, abort)
      await selectTeam(page, teamName)
      await deleteSelectedTeam(page)
      const dialog = page.locator('[data-slot="dialog"]')
      await page.getByText(`${teamName} still owns work`).waitFor({ timeout: 10_000 })
      assert.ok(
        (await admin.organization.listGroups()).items.some(
          (each) => each.groupId === team.groupId,
        ),
        "a team that owns a project is kept when delete is refused",
      )
      assert.ok(
        (await dialog.getByText(made.name, { exact: true }).count()) > 0,
        "the refused delete dialog lists the project the team owns",
      )

      await dialog.getByRole("button", { name: "Move…" }).first().click()
      const move = page.getByRole("dialog", { name: `Move ${made.name}` })
      await move.getByRole("radio", { name: /Just you/ }).click({ timeout: 10_000 })
      await move.getByRole("button", { name: /^Move to/ }).click()
      await waitFor(
        async () =>
          (await everyProject(panel)).channels.find(
            (each) => each.projectId === made.projectId,
          )?.owner.kind,
        (kind) => kind === "person",
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        "the project moved from the team to return to the person",
      )
      await move.waitFor({ state: "detached", timeout: 10_000 })
      await page.keyboard.press("Escape")
      await dialog.waitFor({ state: "detached", timeout: 10_000 })

      await youRow
        .getByRole("button", { name: /^Actions for / })
        .click({ timeout: 10_000 })
      await page
        .getByRole("menuitem", { name: "Remove from team" })
        .click({ timeout: 10_000 })
      await waitFor(
        async () => !(await inTeam()),
        (removed) => removed,
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        "Remove from team to take the person out",
      )
      await youRow.waitFor({ state: "detached", timeout: 10_000 })

      await deleteSelectedTeam(page)
      await waitFor(
        async () =>
          !(await admin.organization.listGroups()).items.some(
            (each) => each.groupId === team.groupId,
          ),
        (gone) => gone,
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        "the empty team to be deleted",
      )
      const after = await admin.organization.listGroups()
      assert.deepEqual(
        after.items.map((each) => each.groupId).sort(),
        before.items.map((each) => each.groupId).sort(),
      )
    } finally {
      await window.close()
    }
  },
)
