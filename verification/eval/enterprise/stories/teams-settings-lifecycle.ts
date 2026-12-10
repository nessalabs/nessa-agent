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
} from "../../src/index.ts"
import { deleteSelectedTeam, openTeams, selectTeam, teamsUi } from "../teams-window.ts"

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
  await flow.waitFor({ state: "detached", timeout: 15_000 })
}

export default story(
  {
    rule: "GROUP-010",
    scenario: "teams-settings-manages-team-and-work",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ people, seed, abort }) => {
    const admin = await people.owner.client()
    const panel = await people.owner.app()
    const before = await admin.groups.list()
    const root = before.groups.find((each) => each.parentId === null)
    assert.ok(root, "the organization has a root group")

    const teamName = `eval-team-${seed}`
    const projectName = `eval-team-proj-${seed}`
    const window = await people.owner.window("chromium")
    const { page } = window
    try {
      await advancedMode(page, abort)
      await openTeams(page, abort)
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
          (await admin.groups.list()).groups.find((each) => each.name === teamName),
        (found) => found !== undefined,
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        `team ${teamName} in the gateway's groups`,
      )
      assert.ok(team)
      await page
        .locator(teamsUi.title, { hasText: teamName })
        .waitFor({ timeout: 10_000 })
      await closeSettings(page, abort)

      const flow = page.locator(".new-channel")
      const head = page.locator(".workspace-sidebar .workspace-section-head").first()
      await head.hover({ timeout: 10_000 })
      await head.locator(".workspace-section-add").click({ timeout: 10_000 })
      await page
        .locator('.new-channel-field[data-step="name"]')
        .fill(`outside-check-${seed}`)
      await page.keyboard.press("Enter")
      await flow
        .locator('.new-channel-asked[data-step="owner"]')
        .waitFor({ timeout: 10_000 })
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
        (await panel.channels.ownerChoices()).owners.some(
          (each) => each.owner.id === team.id,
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

      const originalName = (await admin.groups.members(team.id)).members[0]?.displayName
      assert.ok(originalName, "the added member has a display name in the registry")
      const renamedTo = `${originalName.slice(0, 40)} ${teamName.slice(-6)}`
      for (const [from, to] of [
        [originalName, renamedTo],
        [renamedTo, originalName],
      ] as const) {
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
          async () => (await admin.groups.members(team.id)).members[0]?.displayName,
          (name) => name === to,
          AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
          `registry display name to become ${to}`,
        )
        await waitFor(
          async () => (await youRow.textContent()) ?? "",
          (text) => text.includes(to),
          AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
          `team row to display ${to}`,
        )
      }
      await closeSettings(page, abort)

      await createTeamProjectInWindow(page, projectName, teamName)
      const made = await waitFor(
        async () =>
          (await panel.channels.list()).channels.find(
            (each) => each.name === projectName,
          ),
        (found) => found !== undefined,
        AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
        `project ${projectName} in channels.list`,
      )
      assert.ok(made)
      assert.deepEqual(made.owner, { kind: "group", id: team.id })

      await page
        .locator(".workspace-sidebar nav")
        .getByText(projectName, { exact: true })
        .first()
        .hover({ timeout: 30_000 })
      await page
        .locator(`[data-channel-settings-open="${made.channelId}"]`)
        .click({ timeout: 10_000 })
      const sheet = page.locator("[data-channel-settings]")
      await sheet.locator('[data-channel-settings-tab="access"]').click({
        timeout: 10_000,
      })
      await sheet
        .locator(`[data-project-access="${made.channelId}"]`)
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
        (await admin.groups.list()).groups.some((each) => each.id === team.id),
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
          (await panel.channels.list()).channels.find(
            (each) => each.channelId === made.channelId,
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
          !(await admin.groups.list()).groups.some((each) => each.id === team.id),
        (gone) => gone,
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        "the empty team to be deleted",
      )
      const after = await admin.groups.list()
      assert.deepEqual(
        after.groups.map((each) => each.id).sort(),
        before.groups.map((each) => each.id).sort(),
      )
    } finally {
      await window.close()
    }
  },
)
