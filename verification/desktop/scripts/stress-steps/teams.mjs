import { join } from "node:path"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { css, keys, names } from "../lib/selectors.mjs"
import {
  backToMain,
  INSTANCE,
  leaveTerminalSettings,
  makeChannel,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "teams",
  default: 1,
  what: "teams in Advanced: a team made in Settings › Teams, which New project offers only once the person is in it, put there with the Add people (+) button; the person renamed from their row's ⋯ menu and named back, each name the registry's; a project given to the team, its Access naming the team; deleting the team refused while it owns the project, the project moved back to the person from that dialog, the person taken out again with that menu's Remove from team, and the team then deleted",
  after: 320,
}

/**
 * teams (Advanced): Settings › Teams lists the organization; New team…
 * makes one, named where it opens. Until the person is in it, New project
 * offers the person and the organization but not the team: the gateway
 * decides who may own work. The team's Add people (+) button then puts the window's
 * own person in it (an admin may) and New project offers it; the project is given to
 * the team, and its settings' Access names the team with the person among
 * who can use it. Deleting the team is refused because it owns the project;
 * the dialog lists the project and its Move… gives it back to the person.
 * Remove on the team's page then takes the person out, the window no
 * longer reaches the team, and Delete goes through. The groups are as they were.
 */
export default async function teamsStep(run, step, failures) {
  const page = run.page
  const admin = await connectClient(run.stack.gateway, INSTANCE)
  const panel = await connectClient(run.stack.gateway, INSTANCE, "panel")
  const teamName = `stress-team-${step.index ?? 0}-s${run.knobs.seed}`
  const shoot = (label) =>
    run.evidence
      ? page
          .screenshot({ path: join(run.evidence, `teams-${run.engine}-${label}.png`) })
          .catch(() => {})
      : Promise.resolve()
  const before = await admin.groups.list()
  const root = before.groups[0]
  let teamId = null
  try {
    await openTeams(page)
    const list = page.locator(".settings-teams .teams-list")
    if (
      !(await list.waitFor({ timeout: 15_000 }).then(
        () => true,
        () => false,
      ))
    ) {
      failures.push("Settings › Teams lists no teams in Advanced")
      return
    }
    await shoot("list")
    await list.getByRole("button", { name: "New team…" }).click()
    const rename = page.getByRole("textbox", { name: "Team name" })
    await rename.waitFor({ timeout: 10_000 })
    if (!(await rename.evaluate((input) => document.activeElement === input)))
      failures.push("a new team does not open with its name ready to type")
    await rename.fill(teamName)
    await rename.press(keys.enter)
    const team = await waitFor(async () => {
      const { groups } = await admin.groups.list()
      return groups.find((each) => each.name === teamName) ?? null
    }, 10_000)
    if (!team) {
      failures.push(
        `the team named ${teamName} in Settings is not in the gateway's groups`,
      )
      return
    }
    teamId = team.id
    await page
      .locator(".settings-teams .teams-title", { hasText: teamName })
      .waitFor({ timeout: 10_000 })
    await leaveTerminalSettings(page)

    const flow = page.locator(css.newChannel)
    const head = page.locator(`${css.sidebar} .workspace-section-head`).first()
    await head.hover()
    await head.locator(css.channelAdd).click({ timeout: 10_000 })
    await page
      .locator(`${css.newChannelField}[data-step="name"]`)
      .fill(`stress-teams-out-${step.index ?? 0}`)
    await page.keyboard.press(keys.enter)
    const asked = flow.locator(`${css.newChannelAsked}[data-step="owner"]`)
    await asked.waitFor({ timeout: 10_000 }).catch(() => {})
    let outsideOffers = []
    await waitFor(async () => {
      outsideOffers = await flow.locator('[role="radio"]').allTextContents()
      return outsideOffers.length > 1
    }, 10_000)
    if (outsideOffers.some((each) => each.includes(teamName)))
      failures.push(`New project offers ${teamName} before the person is in it`)
    if (!outsideOffers.some((each) => each.includes(root.name)))
      failures.push(`New project does not offer the organization (${root.name})`)
    await page.keyboard.press(keys.escape)
    await flow.waitFor({ state: "detached", timeout: 10_000 }).catch(() => {})

    await openTeams(page)
    await page
      .locator(".settings-teams .teams-list")
      .getByText(teamName, { exact: true })
      .click({ timeout: 10_000 })
    await page
      .locator(".settings-teams .teams-title", { hasText: teamName })
      .waitFor({ timeout: 10_000 })
    const inTeam = async () =>
      (await panel.channels.ownerChoices()).owners.some(
        (each) => each.owner.id === team.id,
      )
    await page.getByRole("button", { name: "Add people" }).click({ timeout: 10_000 })
    const adding = page.getByRole("dialog", { name: `Add people to ${teamName}` })
    await adding.waitFor({ timeout: 10_000 })
    await shoot("add-people")
    await adding.getByRole("checkbox", { name: /\(you\)$/ }).check({ timeout: 10_000 })
    await adding.getByRole("button", { name: "Add", exact: true }).click()
    await adding.waitFor({ state: "detached", timeout: 10_000 }).catch(() => {})
    if (!(await waitFor(inTeam, 10_000))) {
      failures.push("Add people did not put the person in the team")
      return
    }
    const youRow = page.locator(".settings-teams .teams-item", { hasText: "(you)" })
    if (
      !(await youRow
        .first()
        .waitFor({ timeout: 10_000 })
        .then(
          () => true,
          () => false,
        ))
    )
      failures.push("the team's page does not show the person it just added")
    await renameSelf(page, admin, team.id, teamName, failures, shoot)
    await leaveTerminalSettings(page)

    const made = await makeChannel(run, failures, {
      name: `stress-teams-r${step.index ?? 0}-s${run.knobs.seed}`,
      owner: teamName,
      ownerShot: () => shoot("new"),
    })
    if (!made) return
    if (made.owner?.kind !== "group" || made.owner.id !== team.id)
      failures.push(
        `the project given to ${teamName} is owned by ${JSON.stringify(made.owner)}`,
      )

    const sheet = await openAccess(page, made)
    const ownerName = sheet.locator(".teams-owner-name")
    if (
      !(await waitFor(async () => (await ownerName.textContent()) === teamName, 10_000))
    )
      failures.push(
        `the project's Access names ${await ownerName.textContent()} as owner, not ${teamName}`,
      )
    const reachers = sheet.locator(".teams-section .teams-row-name")
    if (
      !(await waitFor(
        async () =>
          (await reachers.allTextContents()).some((each) => each.endsWith("(you)")),
        10_000,
      ))
    )
      failures.push("the project's Access does not list the person among who can use it")
    await shoot("access")
    await page.keyboard.press(keys.escape)
    await sheet.waitFor({ state: "detached", timeout: 10_000 }).catch(() => {})

    await openTeams(page)
    await page
      .locator(".settings-teams .teams-list")
      .getByText(teamName, { exact: true })
      .click({ timeout: 10_000 })
    await page
      .locator(".settings-teams .teams-title", { hasText: teamName })
      .waitFor({ timeout: 10_000 })
    await shoot("team")
    await page.getByRole("button", { name: "Team actions" }).click()
    await page.getByRole("menuitem", { name: "Delete team…" }).click()
    const dialog = page.getByRole("dialog")
    await dialog.getByRole("button", { name: "Delete", exact: true }).click()
    const refused = page.getByText(`${teamName} still owns work`)
    if (
      !(await refused.waitFor({ timeout: 10_000 }).then(
        () => true,
        () => false,
      ))
    ) {
      failures.push(
        "deleting a team that owns a project was not refused with the work to move",
      )
      return
    }
    if (!(await admin.groups.list()).groups.some((each) => each.id === team.id))
      failures.push("the team that owns a project was deleted anyway")
    if ((await dialog.getByText(made.name, { exact: true }).count()) === 0)
      failures.push("the refused delete does not list the project the team owns")
    await shoot("refused")

    await dialog.getByRole("button", { name: "Move…" }).first().click()
    const move = page.getByRole("dialog", { name: `Move ${made.name}` })
    await move.getByRole("radio", { name: /Just you/ }).click({ timeout: 10_000 })
    await shoot("move")
    await move.getByRole("button", { name: /^Move to/ }).click()
    const back = await waitFor(async () => {
      const { channels } = await run.client.channels.list()
      const now = channels.find((each) => each.channelId === made.channelId)
      return now?.owner.kind === "person" ? now : null
    }, 10_000)
    if (!back) failures.push("the project moved from the team is not the person's again")
    await move.waitFor({ state: "detached", timeout: 10_000 }).catch(() => {})
    await page.keyboard.press(keys.escape)
    await dialog.waitFor({ state: "detached", timeout: 10_000 }).catch(() => {})

    await page
      .locator(".settings-teams .teams-item", { hasText: "(you)" })
      .getByRole("button", { name: /^Actions for / })
      .click({ timeout: 10_000 })
    await page
      .getByRole("menuitem", { name: "Remove from team" })
      .click({ timeout: 10_000 })
    if (!(await waitFor(async () => !(await inTeam()), 10_000)))
      failures.push("Remove did not take the person out of the team")
    if (
      !(await page
        .locator(".settings-teams .teams-item", { hasText: "(you)" })
        .waitFor({ state: "detached", timeout: 10_000 })
        .then(
          () => true,
          () => false,
        ))
    )
      failures.push("the team's page still shows the person it removed")
    await page.getByRole("button", { name: "Team actions" }).click()
    await page.getByRole("menuitem", { name: "Delete team…" }).click()
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Delete", exact: true })
      .click({ timeout: 10_000 })
    const gone = await waitFor(
      async () => !(await admin.groups.list()).groups.some((each) => each.id === team.id),
      10_000,
    )
    if (!gone) failures.push("the team stayed after the project it owned was moved away")
    else teamId = null
    await shoot("deleted")
  } finally {
    await page.keyboard.press(keys.escape).catch(() => {})
    await leaveTerminalSettings(page).catch(() => {})
    if (teamId) {
      failures.push(`the step left ${teamName} behind`)
      const { channels } = await run.client.channels
        .list()
        .catch(() => ({ channels: [] }))
      for (const each of channels)
        if (each.owner?.kind === "group" && each.owner.id === teamId)
          await run.client.channels
            .transfer({
              requestId: `${each.channelId}-teams-cleanup`,
              channelId: each.channelId,
              to: (await panel.channels.ownerChoices()).owners[0].owner,
            })
            .catch(() => {})
      const { revision } = await admin.groups.list()
      await admin.groups.delete(revision, teamId).catch(() => {})
    }
    const ids = (list) => list.groups.map((each) => each.id).join()
    const after = await admin.groups.list().catch(() => null)
    if (after && ids(after) !== ids(before))
      failures.push("the organization's teams are not as they were before the step")
    panel.close()
    admin.close()
    await backToMain(run)
  }
}

async function renameSelf(page, admin, teamId, teamName, failures, shoot) {
  const named = async () => {
    const { revision, members } = await admin.groups.members(teamId)
    return { revision, name: members[0]?.displayName }
  }
  const was = (await named()).name
  if (!was) {
    failures.push("the person the gateway was set up for has no name")
    return
  }
  const row = page.locator(".settings-teams .teams-item", { hasText: "(you)" }).first()
  if (!(await row.textContent())?.includes(was))
    failures.push(`the team's page does not show the person's name ${was}`)
  const to = `${was.slice(0, 40)} ${teamName.slice(-6)}`
  for (const [from, name] of [
    [was, to],
    [to, was],
  ]) {
    await row
      .getByRole("button", { name: `Actions for ${from}` })
      .click({ timeout: 10_000 })
    await page.getByRole("menuitem", { name: "Rename" }).click({ timeout: 10_000 })
    const field = page.getByRole("textbox", { name: "Person's name" })
    await field.waitFor({ timeout: 10_000 })
    if ((await field.inputValue()) !== from)
      failures.push(`Rename opens with ${await field.inputValue()}, not ${from}`)
    await field.fill(name)
    if (name === to) await shoot("rename-person")
    await field.press(keys.enter)
    if (!(await waitFor(async () => (await named()).name === name, 10_000))) {
      failures.push(`renaming the person to ${name} did not reach the registry`)
      return
    }
    if (!(await waitFor(async () => (await row.textContent())?.includes(name), 10_000)))
      failures.push(`the team's page does not show the new name ${name}`)
  }
}

export async function openTeams(page) {
  if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
  await page
    .locator(css.settingsCategory, { hasText: names.teams })
    .click({ timeout: 10_000 })
}

/** A project's Access page, opened from its row in the sidebar; returned open. */
async function openAccess(page, project) {
  await page
    .locator(`${css.sidebar} nav`)
    .getByText(project.name, { exact: true })
    .first()
    .hover({ timeout: 60_000 })
  await page
    .locator(
      `${css.channelSettingsOpen}[data-channel-settings-open="${project.channelId}"]`,
    )
    .click({ timeout: 10_000 })
  const sheet = page.locator(css.channelSettingsDialog)
  await sheet.locator('[data-channel-settings-tab="access"]').click({ timeout: 10_000 })
  await sheet
    .locator(`[data-project-access="${project.channelId}"]`)
    .waitFor({ timeout: 10_000 })
  return sheet
}
