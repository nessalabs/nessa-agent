import { randomUUID } from "node:crypto"
import { join } from "node:path"
import catalog from "../../../../crates/nessa-sdk/data/models.json" with { type: "json" }
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { composerControls, css, keys } from "../lib/selectors.mjs"
import {
  openStressConversation,
  selectedStressConversation,
  selectStressModel,
} from "../lib/stress-conversation.mjs"
import {
  backToMain,
  INSTANCE,
  leaveTerminalSettings,
  makeChannel,
  prompt,
  settled,
} from "../lib/stress-shared.mjs"
import { openTeams } from "./teams.mjs"
import { organizationPays } from "../lib/stress-groups.mjs"

export const plan = {
  knob: "teamChatProfiles",
  needs: ["modelProvider"],
  default: 1,
  what: "team chats pick a profile in the window: a profile added from the team's page in Settings › Teams (Add profile, its sheet's name, agent and model) is listed by the gateway for the team; in a project the team owns, a new chat with that one profile shows it on the composer and its first message runs bound to it; a chat that still shows that sole default keeps a binding made by another client; with a second profile a new chat shows none, Send opens the profile menu instead of sending, and the profile picked there sends the message bound to it",
  after: 322,
}

export default async function teamChatProfileStep(run, step, failures) {
  const { page } = run
  const admin = await connectClient(run.stack.gateway, INSTANCE)
  const base = `stress-tcp${step.index ?? 0}-s${run.knobs.seed}`
  const shoot = (label) =>
    run.evidence
      ? page
          .screenshot({
            path: join(run.evidence, `team-chat-profile-${run.engine}-${label}.png`),
          })
          .catch(() => {})
      : Promise.resolve()
  const made = { teamId: null, channelId: null, profiles: [] }
  try {
    const model = (await readWithReviews(run.client, run.main.id)).runtime?.model
    if (!model) {
      failures.push("the main conversation names no model for a team profile")
      return
    }
    const listed = await admin.groups.list()
    const root = listed.groups.find((each) => each.parentId == null)
    await organizationPays(run, admin, root.id)
    const teamName = `${base} team`
    const team = await admin.groups.create(listed.revision, root.id, teamName)
    made.teamId = team.groupId

    await openTeams(page)
    await page
      .locator(".settings-teams .teams-list")
      .getByText(teamName, { exact: true })
      .click({ timeout: 10_000 })
    await page
      .locator(".settings-teams .teams-title", { hasText: teamName })
      .waitFor({ timeout: 10_000 })
    await page.getByRole("button", { name: "Add people" }).click({ timeout: 10_000 })
    const adding = page.getByRole("dialog", { name: `Add people to ${teamName}` })
    await adding.getByRole("checkbox", { name: /\(you\)$/ }).check({ timeout: 10_000 })
    await adding.getByRole("button", { name: "Add", exact: true }).click()
    await adding.waitFor({ state: "detached", timeout: 10_000 }).catch(() => {})

    const firstName = `${base} first`
    await page.getByRole("button", { name: "Add profile" }).click({ timeout: 10_000 })
    const sheet = page.getByRole("dialog", { name: "New profile" })
    await sheet.getByRole("textbox", { name: "Profile name" }).fill(firstName)
    const listedModel = catalog.models.find((each) => each.modelId === model)
    if (!listedModel) {
      failures.push(`the catalogue does not list ${model} for the profile sheet`)
      return
    }
    await selectStressModel(
      page,
      sheet.locator(".teams-profile-model"),
      listedModel.displayName,
    )
    await shoot("sheet")
    await sheet.getByRole("button", { name: "Save", exact: true }).click()
    await sheet.waitFor({ state: "detached", timeout: 10_000 }).catch(() => {})
    const first = await waitFor(async () => {
      const { profiles } = await admin.team.profiles(team.groupId)
      return profiles.find((each) => each.name === firstName) ?? null
    }, 10_000)
    if (!first) {
      failures.push("the profile added on the team's page is not listed for the team")
      return
    }
    made.profiles.push(first.profileId)
    if (first.agent !== run.stack.agent || first.model !== model)
      failures.push(
        `the profile added on the team's page runs ${first.agent} ${first.model}, not ${run.stack.agent} ${model}`,
      )
    const row = page.locator(`[data-profile-row="${first.profileId}"]`)
    if (
      !(await row.waitFor({ timeout: 10_000 }).then(
        () => true,
        () => false,
      ))
    )
      failures.push("the team's page does not list the profile it just added")
    await shoot("team")
    await leaveTerminalSettings(page)

    const channel = await makeChannel(run, failures, {
      name: `${base} project`,
      owner: teamName,
      coordinator: false,
    })
    if (!channel) return
    made.channelId = channel.channelId

    const boundTo = async (conversationId) =>
      (await admin.team.profilesFor({ conversationId })).conversationProfileId
    const home = () => page.locator(`${css.focusedPane} ${css.paneHome}`)
    const chip = () => home().locator("[data-profile-picker]")

    await home().locator(css.field).waitFor({ timeout: 15_000 })
    const preselected = await waitFor(
      async () => (await chip().getAttribute("aria-label")) === `Profile: ${firstName}`,
      10_000,
    )
    if (!preselected)
      failures.push(
        `a new team chat with one profile shows ${await chip().getAttribute("aria-label")}, not that profile`,
      )
    await shoot("one")
    const one = prompt(run, STRESS.reply, step, " one profile")
    await home().locator(css.field).fill(one)
    await home()
      .getByRole(...composerControls.send)
      .click({ timeout: 10_000 })
    const oneId = await waitFor(() => selectedStressConversation(page, one), 30_000)
    if (!oneId) {
      failures.push("the first message of a team chat with one profile was never listed")
      return
    }
    await settled(run, oneId, new Set(), one, "completed", failures)
    if ((await boundTo(oneId)) !== first.profileId)
      failures.push("the team chat with one profile did not run bound to it")

    const staleId = randomUUID()
    const staleTitle = prompt(run, STRESS.reply, step, " before binding")
    const { owners } = await run.client.channels.ownerChoices()
    const personal = owners.find((each) => each.owner.kind === "person")
    const teamOwner = owners.find(
      (each) => each.owner.kind === "group" && each.owner.id === team.groupId,
    )
    if (!personal || !teamOwner) {
      failures.push("the channel's person and team transfer options were not available")
      return
    }
    await run.client.channels.transfer({
      requestId: `${staleId}-personal`,
      channelId: channel.channelId,
      to: personal.owner,
    })
    await admin.conversation.create({
      conversationId: staleId,
      channelId: channel.channelId,
      agent: first.agent,
      model: first.model,
    })
    await admin.conversation.submit(admin.conversation.prepare(staleId, staleTitle))
    const { view } = await settled(
      run,
      staleId,
      new Set(),
      staleTitle,
      "completed",
      failures,
    )
    if (!view) return
    await run.client.channels.transfer({
      requestId: `${staleId}-team`,
      channelId: channel.channelId,
      to: teamOwner.owner,
    })
    if ((await boundTo(staleId)) !== undefined) {
      failures.push("the existing chat was already bound before the stale default read")
      return
    }
    await openStressConversation(page, staleId, staleTitle)
    if (
      !(await waitFor(
        async () => (await chip().getAttribute("aria-label")) === `Profile: ${firstName}`,
        10_000,
      ))
    ) {
      failures.push(
        "the unbound chat did not show its sole default before another choice",
      )
      return
    }

    const { revision } = await admin.team.profiles(team.groupId)
    const second = await admin.team.saveProfile(revision, {
      ownerId: team.groupId,
      name: `${base} second`,
      agent: first.agent,
      model: first.model,
    })
    made.profiles.push(second.profileId)

    await admin.team.setProfile(staleId, second.profileId)
    if ((await chip().getAttribute("aria-label")) !== `Profile: ${firstName}`) {
      failures.push(
        "the composer refreshed before Send, so the stale default race was missed",
      )
      return
    }
    const stale = prompt(run, STRESS.reply, step, " cached default")
    await home().locator(css.field).fill(stale)
    await home()
      .getByRole(...composerControls.send)
      .click({ timeout: 10_000 })
    const seen = new Set(view.messages.map((message) => message.executionId))
    await settled(run, staleId, seen, stale, "completed", failures)
    if ((await boundTo(staleId)) !== second.profileId)
      failures.push("Send with a stale default replaced the other client's profile")
    if (
      !(await waitFor(
        async () =>
          (await chip().getAttribute("aria-label")) === `Profile: ${base} second`,
        10_000,
      ))
    )
      failures.push("the composer did not show the profile kept by the gateway")
    await shoot("kept")

    await page.keyboard.press(keys.newSession)
    await home().locator(css.field).waitFor({ timeout: 15_000 })
    await chip().waitFor({ timeout: 10_000 })
    const unchosen = await waitFor(
      async () => (await chip().getAttribute("data-unchosen")) !== null,
      10_000,
    )
    if (!unchosen)
      failures.push(
        `a new team chat with two profiles shows ${await chip().getAttribute("aria-label")}`,
      )
    const two = prompt(run, STRESS.reply, step, " two profiles")
    await home().locator(css.field).fill(two)
    await home()
      .getByRole(...composerControls.send)
      .click({ timeout: 10_000 })
    const choice = page.locator(`[data-profile="${second.profileId}"]`)
    if (
      !(await choice.waitFor({ timeout: 10_000 }).then(
        () => true,
        () => false,
      ))
    ) {
      failures.push("Send in a team chat with no profile did not open the profile menu")
      return
    }
    if ((await home().locator(css.field).inputValue()) !== two)
      failures.push("Send in a team chat with no profile did not keep the message")
    await shoot("ask")
    await choice.click()
    const twoId = await waitFor(() => selectedStressConversation(page, two), 30_000)
    if (!twoId) {
      failures.push("the message sent after picking a profile was never listed")
      return
    }
    await settled(run, twoId, new Set(), two, "completed", failures)
    if ((await boundTo(twoId)) !== second.profileId)
      failures.push("the team chat did not run bound to the profile picked on Send")
  } finally {
    await page.keyboard.press(keys.escape).catch(() => {})
    await leaveTerminalSettings(page).catch(() => {})
    if (made.channelId) {
      const { owners } = await run.client.channels
        .ownerChoices()
        .catch(() => ({ owners: [] }))
      const person = owners.find((each) => each.owner.kind === "person")
      if (person)
        await run.client.channels
          .transfer({
            requestId: `${made.channelId}-tcp-back`,
            channelId: made.channelId,
            to: person.owner,
          })
          .catch((error) =>
            failures.push(`moving the project back: ${error.code ?? error}`),
          )
    }
    for (const profileId of made.profiles) {
      const { revision } = await admin.team.profiles().catch(() => ({ revision: 0 }))
      await admin.team
        .removeProfile(revision, profileId)
        .catch((error) => failures.push(`removing ${profileId}: ${error.code ?? error}`))
    }
    if (made.teamId) {
      const { revision, groups } = await admin.groups.list()
      const left = groups.find((each) => each.id === made.teamId)
      if (left) {
        const { members } = await admin.groups
          .members(made.teamId)
          .catch(() => ({ members: [] }))
        let at = revision
        for (const member of members)
          at = (
            await admin.groups
              .removeMember(at, made.teamId, member.membershipId)
              .catch(() => ({ revision: at }))
          ).revision
        await admin.groups
          .delete(at, made.teamId)
          .catch((error) => failures.push(`deleting the team: ${error.code ?? error}`))
      }
      const { groups: after } = await admin.groups.list()
      if (after.some((each) => each.id === made.teamId))
        failures.push(`the step left ${made.teamId} behind`)
    }
    admin.close()
    await backToMain(run)
  }
}
