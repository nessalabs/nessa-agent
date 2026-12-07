import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { PHRASES } from "../../../../scripts/mcp-test-server/scenarios/enterprise/P2-5.mjs"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { composerControls, costLimits, css, keys } from "../lib/selectors.mjs"
import { selectedStressConversation } from "../lib/stress-conversation.mjs"
import { organizationPays } from "../lib/stress-groups.mjs"
import {
  backToMain,
  ended,
  INSTANCE,
  makeChannel,
  prompt,
  send,
  settled,
} from "../lib/stress-shared.mjs"
import { smokeAnswer } from "./enterpriseSmoke.mjs"

export const plan = {
  knob: "budgetExhausteds",
  default: 1,
  what: "a team chat typed in the window whose team's day limit has no room left ends its turn showing budgetExhausted (team scope, day, the UTC day's end) in place of the agent's own failure, the window shows one line saying the team reached its cost limit, no other turn of the chat shows it, and once the admin removes the limit the next turn reaches the model through the egress",
  after: 901,
  needs: ["modelProvider"],
}

const PROVIDERS = { claude: "anthropic", codex: "openai" }
const DAY_MS = 86_400_000

async function endedTurn(run, conversationId, text, seconds = 120) {
  const end = Date.now() + seconds * 1000
  let turn
  do {
    const view = await readWithReviews(run.client, conversationId).catch(() => null)
    turn = view?.messages.find((each) => each.userText === text)
    if (turn && ended(turn)) return { view, turn }
    await new Promise((resolve) => setTimeout(resolve, 250))
  } while (Date.now() < end)
  return { view: null, turn }
}

export default async function budgetExhaustedStep(run, step, failures) {
  const provider = PROVIDERS[run.stack.agent]
  if (!provider) return
  const say = (message) => failures.push(`budgetExhausted: ${message}`)
  const { page } = run
  const fake = run.stack.fixtures.modelProvider
  const admin = await connectClient(run.stack.gateway, INSTANCE)
  const base = `stress-be${step.index ?? 0}-s${run.knobs.seed}`
  const account = `${base}-team`
  const made = {
    teamId: null,
    channelId: null,
    profileId: null,
    keyed: false,
    limited: null,
  }
  const problems = []
  try {
    const listed = await admin.groups.list()
    const root = listed.groups.find((each) => each.parentId == null)
    await organizationPays(run, admin, root.id)
    const teamName = `${base} team`
    const team = await admin.groups.create(listed.revision, root.id, teamName)
    made.teamId = team.groupId
    const session = await run.client.auth.session()
    await run.client.groups.addMember(
      (await admin.groups.list()).revision,
      team.groupId,
      session.membershipId,
    )
    const { revision } = await admin.team.profiles(team.groupId)
    const saved = await admin.team.saveProfile(revision, {
      ownerId: team.groupId,
      name: `${base} profile`,
      agent: run.stack.agent,
      model: run.stack.profile.model,
    })
    made.profileId = saved.profileId
    const owned = await admin.modelAccounts.get(team.groupId)
    made.keyed = true
    await admin.modelAccounts.setKey(
      `${base}-key`,
      owned.revision,
      team.groupId,
      provider,
      fake.key(account),
    )
    const scope = { kind: "team", id: team.groupId }
    const limits = await admin.budgets.list()
    await admin.budgets.set(`${base}-limit`, limits.revision, scope, "day", 1)
    made.limited = scope
    const channel = await makeChannel(run, problems, {
      name: `${base} project`,
      owner: teamName,
      coordinator: false,
    })
    if (!channel) return
    made.channelId = channel.channelId

    const refused = prompt(run, PHRASES.enterpriseSmoke, step, " over the limit")
    const before = Date.now()
    const home = page.locator(`${css.focusedPane} ${css.paneHome}`)
    await home.locator(css.field).waitFor({ timeout: 15_000 })
    await home.locator(css.field).fill(refused)
    await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
    const conversationId = await waitFor(
      () => selectedStressConversation(page, refused),
      30_000,
    )
    if (!conversationId) {
      say("the team chat's first message was never listed")
      return
    }
    run.checked.push(conversationId)
    const { turn } = await endedTurn(run, conversationId, refused)
    if (!turn) {
      say("the refused turn never ended")
      return
    }
    if (!["failed", "cancelled"].includes(turn.status))
      say(`the refused turn ended ${turn.status}, not failed or stopped`)
    const exhausted = turn.budgetExhausted
    if (!exhausted)
      say(
        `the refused turn shows no budgetExhausted: ${JSON.stringify(turn.error ?? null)}`,
      )
    else {
      if (exhausted.scope !== "team" || exhausted.period !== "day")
        say(`the refused turn names ${exhausted.scope} ${exhausted.period}, not team day`)
      const ends = [before - 60_000, before, Date.now()].map(
        (at) => (Math.floor(at / DAY_MS) + 1) * DAY_MS,
      )
      if (!ends.includes(exhausted.periodEndMs))
        say(
          `the refused turn's period ends at ${exhausted.periodEndMs}, not the UTC midnight`,
        )
      if (turn.authenticationRequired || turn.usageLimit)
        say("the refused turn also shows the agent's own sign-in or usage failure")
    }
    if (smokeAnswer(turn.parts)?.status === 200)
      say("the refused turn's model call was answered 200")
    const line = page.locator(`${css.focusedPane} ${costLimits.stop}`)
    const shown = await line
      .first()
      .waitFor({ timeout: 15_000 })
      .then(() => true)
      .catch(() => false)
    if (!shown) say("the window shows no cost limit line for the refused turn")
    else {
      const words = (await line.first().locator("span").textContent())?.trim()
      if ((await line.count()) !== 1)
        say(`the window shows ${await line.count()} cost limit lines`)
      if ((await line.first().getAttribute("data-usage-stop")) !== "team")
        say("the window's cost limit line does not name the team")
      if (words !== "This team reached its cost limit.")
        say(`the window's cost limit line says ${JSON.stringify(words)}`)
    }

    const current = await admin.budgets.list()
    await admin.budgets.remove(`${base}-unlimit`, current.revision, made.limited, "day")
    made.limited = null
    const after = prompt(run, PHRASES.enterpriseSmoke, step, " after the limit")
    const seen = await send(run, conversationId, after, problems)
    const { view } = await settled(
      run,
      conversationId,
      seen,
      after,
      "completed",
      problems,
    )
    const next = view?.messages.find((each) => each.userText === after)
    if (next) {
      if (next.budgetExhausted)
        say("the turn after the limit was removed shows budgetExhausted")
      if (smokeAnswer(next.parts)?.status !== 200)
        say(
          `the turn after the limit was removed called the model with ${smokeAnswer(next.parts)?.status}`,
        )
    }
    const stillRefused = view?.messages.filter((each) => each.budgetExhausted) ?? []
    if (stillRefused.length !== 1)
      say(`${stillRefused.length} turns of the chat show budgetExhausted, not 1`)
  } finally {
    for (const problem of problems) say(problem)
    if (made.limited)
      await admin.budgets
        .list()
        .then((current) =>
          admin.budgets.remove(
            `${base}-unlimit-cleanup`,
            current.revision,
            made.limited,
            "day",
          ),
        )
        .catch((error) => say(`the team's limit was not removed: ${error}`))
    if (made.keyed)
      await admin.modelAccounts
        .get(made.teamId)
        .then((owned) =>
          admin.modelAccounts.clearKey(
            `${base}-key-cleanup`,
            owned.revision,
            made.teamId,
            provider,
          ),
        )
        .catch((error) => say(`the team's key was not cleared: ${error}`))
    await page.keyboard.press(keys.escape).catch(() => {})
    const { owners } = await run.client.channels
      .ownerChoices()
      .catch(() => ({ owners: [] }))
    const person = owners.find((each) => each.owner.kind === "person")
    if (made.channelId && person)
      await run.client.channels
        .transfer({
          requestId: `${made.channelId}-be-back`,
          channelId: made.channelId,
          to: person.owner,
        })
        .catch((error) => say(`moving the project back: ${error.code ?? error}`))
    if (made.profileId) {
      const { revision } = await admin.team.profiles().catch(() => ({ revision: 0 }))
      await admin.team
        .removeProfile(revision, made.profileId)
        .catch((error) => say(`removing the profile: ${error.code ?? error}`))
    }
    if (made.teamId) {
      const { revision } = await admin.groups.list()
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
        .catch((error) => say(`deleting the team: ${error.code ?? error}`))
    }
    admin.close()
    await backToMain(run)
  }
}
