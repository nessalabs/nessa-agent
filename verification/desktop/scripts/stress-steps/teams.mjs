import { join } from "node:path"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { CannotRun } from "../lib/cli.mjs"
import { connectApp, connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { css, keys, names } from "../lib/selectors.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { INSTANCE, leaveTerminalSettings, makeChannel } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "teams",
  default: 1,
  what: "teams in Advanced: a team made in Settings › Teams, which New project does not offer the person (not in it) while it offers the organization; a project given to the organization, its Access naming it and moving it back to the person; deleting a team that owns another member's project refused until that project moves away, then deleted",
  after: 320,
}

/**
 * teams (Advanced): Settings › Teams lists the organization; New team…
 * makes one, named where it opens. New project asks who should own it and
 * lists the person and the organization, never the new team, which the
 * person is not in (an admin cannot put themselves in a team): the gateway
 * decides who may own work. The project is given to the organization; its
 * settings' Access names it and Change… moves it back to the person. A
 * member put in the team gives it a project of their own; deleting the
 * team in Settings is then refused (it owns work), and goes through once
 * the member moves the project away. The groups are as they were.
 */
export default async function teamsStep(run, step, failures) {
  const page = run.page
  const admin = await connectClient(run.stack.gateway, INSTANCE)
  const base = `stress-team-${step.index ?? 0}-s${run.knobs.seed}`
  const teamName = base
  const shoot = (label) =>
    run.evidence
      ? page
          .screenshot({ path: join(run.evidence, `teams-${run.engine}-${label}.png`) })
          .catch(() => {})
      : Promise.resolve()
  const before = await admin.groups.list()
  const root = before.groups[0]
  let member = null
  let memberChannel = null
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
    await shoot("team")
    await leaveTerminalSettings(page)

    const offered = []
    const made = await makeChannel(run, failures, {
      name: `stress-teams-r${step.index ?? 0}-s${run.knobs.seed}`,
      owner: root.name,
      ownerShot: async () => {
        offered.push(
          ...(await page.locator(`${css.newChannel} [role="radio"]`).allTextContents()),
        )
        await shoot("new")
      },
    })
    if (!made) return
    if (offered.some((each) => each.includes(teamName)))
      failures.push(`New project offers ${teamName}, which the person is not in`)
    if (!offered.some((each) => each.includes(root.name)))
      failures.push(`New project does not offer the organization (${root.name})`)
    if (made.owner?.kind !== "group" || made.owner.id !== root.id)
      failures.push(
        `the project given to ${root.name} is owned by ${JSON.stringify(made.owner)}`,
      )

    const sheet = await openAccess(page, made)
    const ownerName = sheet.locator(".teams-owner-name")
    if (
      !(await waitFor(async () => (await ownerName.textContent()) === root.name, 10_000))
    )
      failures.push(
        `the project's Access names ${await ownerName.textContent()} as owner, not ${root.name}`,
      )
    const reachers = sheet.locator(".teams-section .teams-row-name")
    if (
      !(await waitFor(
        async () =>
          (await reachers.allTextContents()).some((each) => each.startsWith("You")),
        10_000,
      ))
    )
      failures.push("the project's Access does not list the person among who can use it")
    await shoot("access")
    await sheet.getByRole("button", { name: "Change…" }).click()
    const move = page.getByRole("dialog", { name: `Move ${made.name}` })
    await move.getByRole("radio", { name: /^Just you/ }).click({ timeout: 10_000 })
    await shoot("move")
    await move.getByRole("button", { name: /^Move to/ }).click()
    const back = await waitFor(async () => {
      const { channels } = await run.client.channels.list()
      const now = channels.find((each) => each.channelId === made.channelId)
      return now?.owner.kind === "person" ? now : null
    }, 10_000)
    if (!back) failures.push("the project moved from Access is not the person's again")
    if (
      !(await waitFor(async () => (await ownerName.textContent()) === "Just you", 10_000))
    )
      failures.push("Access does not name the person as owner after the move")
    await page.keyboard.press(keys.escape)
    await sheet.waitFor({ state: "detached", timeout: 10_000 }).catch(() => {})

    member = await teamMember(run, admin, base, team.id)
    const model = (await readWithReviews(run.client, run.main.id)).runtime?.model
    memberChannel = await member.client.channels.create({
      requestId: `${base}-owned`,
      name: `${base} owned`,
      agent: run.stack.agent,
      model,
      coordinator: false,
      owner: { kind: "group", id: team.id },
    })

    await openTeams(page)
    await page
      .locator(".settings-teams .teams-list")
      .getByText(teamName, { exact: true })
      .click({ timeout: 10_000 })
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
    await shoot("refused")

    await member.client.channels.transfer({
      requestId: `${base}-owned-back`,
      channelId: memberChannel.channelId,
      to: { kind: "person", id: member.principalId },
    })
    memberChannel = null
    await dialog
      .getByRole("button", { name: "Delete", exact: true })
      .click({ timeout: 10_000 })
    const gone = await waitFor(
      async () => !(await admin.groups.list()).groups.some((each) => each.id === team.id),
      10_000,
    )
    if (!gone) failures.push("the team stayed after the project it owned was moved away")
    else teamId = null
    await page
      .locator(".settings-teams .teams-list")
      .waitFor({ timeout: 10_000 })
      .catch(() => failures.push("deleting the open team does not go back to the list"))
    await shoot("deleted")
  } finally {
    await page.keyboard.press(keys.escape).catch(() => {})
    await leaveTerminalSettings(page).catch(() => {})
    if (memberChannel)
      await member.client.channels
        .transfer({
          requestId: `${base}-owned-cleanup`,
          channelId: memberChannel.channelId,
          to: { kind: "person", id: member.principalId },
        })
        .catch(() => {})
    if (teamId) {
      failures.push(`the step left ${teamName} behind`)
      const { revision } = await admin.groups.list()
      await admin.groups.delete(revision, teamId).catch(() => {})
    }
    const ids = (list) => list.groups.map((each) => each.id).join()
    const after = await admin.groups.list().catch(() => null)
    if (after && ids(after) !== ids(before))
      failures.push("the organization's teams are not as they were before the step")
    member?.client.close()
    admin.close()
    await openStressConversation(page, run.main.id, run.main.title).catch(() => {})
  }
}

/** A person issued their own credential and put in the team by the admin. */
async function teamMember(run, admin, base, teamId) {
  const { organizationId, gatewayId } = await admin.auth.session()
  const principalId = `${base}-member`
  const membershipId = `${principalId}-membership`
  const issued = await admin.credentials.issue({
    principal: { id: principalId, kind: "human" },
    membership: {
      id: membershipId,
      principalId,
      organizationId,
      role: "member",
      state: "active",
    },
    expiresAt: null,
    grants: ["conversation.read", "conversation.write"].map((action) => ({
      action,
      resource: { organizationId, id: gatewayId },
    })),
  })
  if (typeof issued.secret !== "string")
    throw new CannotRun(`${principalId} was issued no secret to connect with`)
  const { revision } = await admin.groups.list()
  await admin.groups.addMember(revision, teamId, membershipId)
  const client = await connectApp(run.stack.gateway, `${INSTANCE}-${base}`, issued.secret)
  return { principalId, client }
}

async function openTeams(page) {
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
