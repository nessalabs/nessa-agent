import {
  PHRASES,
  SAID,
} from "../../../../scripts/mcp-test-server/scenarios/enterprise/P2-5.mjs"
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { composerControls, css, keys } from "../lib/selectors.mjs"
import { selectedStressConversation } from "../lib/stress-conversation.mjs"
import { organizationPays } from "../lib/stress-groups.mjs"
import {
  backToMain,
  INSTANCE,
  makeChannel,
  prompt,
  send,
  settled,
} from "../lib/stress-shared.mjs"

export const plan = {
  knob: "enterpriseSmokes",
  default: 1,
  what: "a team chat started in the window runs its agent on this machine with the gateway's own egress as its model endpoint: each turn's model call carries a turn token minted for that turn by the token helper, never a provider key, the egress pays it with the team's key, and the next turn in the same chat gets a token of its own; a personal chat whose agent is open when its project moves to the team reaches the model through the egress on its next turn",
  after: 900,
  needs: ["modelProvider"],
}

const PROVIDERS = { claude: "anthropic", codex: "openai" }

export function smokeAnswer(parts) {
  const text = JSON.stringify(parts ?? [])
  const at = text.indexOf(SAID.enterpriseSmoke)
  if (at < 0) return null
  const tail = text.slice(at)
  return {
    status: Number(/status=(\d+)/.exec(tail)?.[1] ?? NaN),
    providerRequestId: /provider=(req_fake_\d+)/.exec(tail)?.[1] ?? null,
    credential: /credential=([0-9a-f]{16}|none)/.exec(tail)?.[1] ?? null,
    token: /token=([A-Za-z0-9._-]+)/.exec(tail)?.[1] ?? null,
  }
}

export function claimsOf(token) {
  const [, body] = (token ?? "").split(".")
  try {
    return JSON.parse(Buffer.from(body ?? "", "base64url").toString("utf8"))
  } catch {
    return null
  }
}

export function smokeFailures(answer, seen, { account, execution }) {
  if (!answer) return ["the smoke turn said no model answer"]
  const failures = []
  if (answer.status !== 200)
    failures.push(`the smoke model call answered ${answer.status}`)
  if (!answer.token?.startsWith("nt1."))
    failures.push(`the agent's helper printed no turn token: ${answer.token}`)
  else if (claimsOf(answer.token)?.turn !== execution)
    failures.push(
      `the turn token names turn ${claimsOf(answer.token)?.turn}, not ${execution}`,
    )
  const upstream = seen.find(
    (record) => record.providerRequestId === answer.providerRequestId,
  )
  if (!upstream) failures.push(`the fake provider never saw ${answer.providerRequestId}`)
  else {
    if (upstream.credential !== "known")
      failures.push(
        `${answer.providerRequestId} reached the provider with an ${upstream.credential} credential`,
      )
    else if (upstream.account !== account)
      failures.push(
        `${answer.providerRequestId} was paid by ${upstream.account}, not ${account}`,
      )
    if (
      upstream.fingerprint &&
      answer.credential &&
      upstream.fingerprint.slice(0, 12) === answer.credential.slice(0, 12)
    )
      failures.push("the agent's own credential reached the provider")
  }
  return failures
}

const turnOf = (view, text) => view?.messages.find((each) => each.userText === text)

async function checked(run, conversationId, seen, text, account, failures) {
  const { view } = await settled(run, conversationId, seen, text, "completed", failures)
  const turn = turnOf(view, text)
  if (!turn) return null
  const answer = smokeAnswer(turn.parts)
  failures.push(
    ...smokeFailures(answer, run.stack.fixtures.modelProvider.seen(), {
      account,
      execution: turn.executionId,
    }),
  )
  return answer
}

export default async function enterpriseSmokeStep(run, step, failures) {
  const provider = PROVIDERS[run.stack.agent]
  if (!provider) return
  const say = (message) => failures.push(`enterpriseSmoke: ${message}`)
  const { page } = run
  const fake = run.stack.fixtures.modelProvider
  const admin = await connectClient(run.stack.gateway, INSTANCE)
  const base = `stress-es${step.index ?? 0}-s${run.knobs.seed}`
  const account = `${base}-team`
  const made = {
    teamId: null,
    channelId: null,
    movedId: null,
    profileId: null,
    keyed: false,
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
    const channel = await makeChannel(run, problems, {
      name: `${base} project`,
      owner: teamName,
      coordinator: false,
    })
    if (!channel) return
    made.channelId = channel.channelId

    const first = prompt(run, PHRASES.enterpriseSmoke, step, " first")
    const home = page.locator(`${css.focusedPane} ${css.paneHome}`)
    await home.locator(css.field).waitFor({ timeout: 15_000 })
    await home.locator(css.field).fill(first)
    await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
    const conversationId = await waitFor(
      () => selectedStressConversation(page, first),
      30_000,
    )
    if (!conversationId) {
      say("the team chat's first message was never listed")
      return
    }
    run.checked.push(conversationId)
    const earlier = await checked(
      run,
      conversationId,
      new Set(),
      first,
      account,
      problems,
    )
    if (!earlier) return
    const second = prompt(run, PHRASES.enterpriseSmoke, step, " second")
    const seen = await send(run, conversationId, second, problems)
    const later = await checked(run, conversationId, seen, second, account, problems)
    if (later?.token && later.token === earlier.token)
      say("the second turn called the model with the first turn's token")

    const personal = await makeChannel(run, problems, {
      name: `${base} moved project`,
      coordinator: false,
    })
    if (!personal) return
    made.movedId = personal.channelId
    const before = prompt(run, STRESS.reply, step, " personal")
    await home.locator(css.field).waitFor({ timeout: 15_000 })
    await home.locator(css.field).fill(before)
    await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
    const movedChat = await waitFor(
      () => selectedStressConversation(page, before),
      30_000,
    )
    if (!movedChat) {
      say("the personal chat's first message was never listed")
      return
    }
    run.checked.push(movedChat)
    const { view: opened } = await settled(
      run,
      movedChat,
      new Set(),
      before,
      "completed",
      problems,
    )
    if (!opened) return
    await run.client.channels.transfer({
      requestId: `${base}-move`,
      channelId: personal.channelId,
      to: { kind: "group", id: team.groupId },
      profileId: saved.profileId,
    })
    const after = prompt(run, PHRASES.enterpriseSmoke, step, " moved")
    const movedSeen = await send(run, movedChat, after, problems)
    await checked(run, movedChat, movedSeen, after, account, problems)
  } finally {
    for (const problem of problems) say(problem)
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
    for (const channelId of [made.channelId, made.movedId])
      if (channelId && person)
        await run.client.channels
          .transfer({
            requestId: `${channelId}-es-back`,
            channelId,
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
