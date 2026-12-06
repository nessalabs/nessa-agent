import catalog from "../../../../crates/nessa-sdk/data/models.json" with { type: "json" }
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { composerControls, css, keys } from "../lib/selectors.mjs"
import { selectedStressConversation } from "../lib/stress-conversation.mjs"
import { organizationPays, refusal } from "../lib/stress-groups.mjs"
import {
  backToMain,
  INSTANCE,
  makeChannel,
  prompt,
  send,
  settled,
} from "../lib/stress-shared.mjs"

export const plan = {
  knob: "payerFixed",
  default: 1,
  needs: ["modelProvider"],
  what: "a team turn runs on its profile's model and its payer is fixed when it starts: a chat the person starts in the window on another model is moved to the profile's before its turn, a team with no key is paid by the organization as a fallback, the next message after the admin gives the team a key is paid by the team while the earlier turn still shows the organization, the person cannot change the team chat's model, and with no key anywhere the message is refused model_account_missing and never runs",
  after: 356,
}

const PROVIDERS = { claude: "anthropic", codex: "openai" }

const facts = (view, text) =>
  view?.messages.find((each) => each.userText === text)?.turnFacts

export default async function payerFixedStep(run, step, failures) {
  const provider = PROVIDERS[run.stack.agent]
  if (!provider) return
  const { page } = run
  const fake = run.stack.fixtures.modelProvider
  const admin = await connectClient(run.stack.gateway, INSTANCE)
  const base = `stress-pf${step.index ?? 0}-s${run.knobs.seed}`
  const made = { teamId: null, rootId: null, channelId: null, profileId: null }
  let teamKeyed = false
  try {
    const model = (await readWithReviews(run.client, run.main.id)).runtime?.model
    const listedModel = catalog.models.find((each) => each.modelId === model)
    const other = catalog.models.find(
      (each) => each.provider === listedModel?.provider && each.modelId !== model,
    )
    if (!other) {
      failures.push(
        `the catalogue lists no second ${listedModel?.provider} model beside ${model}`,
      )
      return
    }
    const listed = await admin.groups.list()
    const root = listed.groups.find((each) => each.parentId == null)
    made.rootId = root.id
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
      model: other.modelId,
    })
    made.profileId = saved.profileId

    const channel = await makeChannel(run, failures, {
      name: `${base} project`,
      owner: teamName,
      coordinator: false,
    })
    if (!channel) return
    made.channelId = channel.channelId

    const first = prompt(run, STRESS.reply, step, " fallback")
    const home = page.locator(`${css.focusedPane} ${css.paneHome}`)
    await home.locator(css.field).waitFor({ timeout: 15_000 })
    await home.locator(css.field).fill(first)
    await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
    const conversationId = await waitFor(
      () => selectedStressConversation(page, first),
      30_000,
    )
    if (!conversationId) {
      failures.push("the first message of the team chat was never listed")
      return
    }
    run.checked.push(conversationId)
    const { view: fallback } = await settled(
      run,
      conversationId,
      new Set(),
      first,
      "completed",
      failures,
    )
    if (!fallback) return
    if (fallback.runtime?.model !== other.modelId)
      failures.push(
        `a team chat started on ${model} ran its turn on ${fallback.runtime?.model}, not its profile's ${other.modelId}`,
      )
    const expectFacts = (got, want, what) => {
      const keys = Object.keys(want)
      if (!got || keys.some((key) => got[key] !== want[key]))
        failures.push(
          `${what} carries facts ${JSON.stringify(got)}, not ${JSON.stringify(want)}`,
        )
    }
    expectFacts(
      facts(fallback, first),
      {
        initiatorId: session.principalId,
        owningGroupId: team.groupId,
        payerKind: "organization",
        payerId: root.id,
        payerFallback: true,
        profileId: saved.profileId,
      },
      "a turn of a team with no key",
    )

    const account = await admin.modelAccounts.get(team.groupId)
    teamKeyed = true
    await admin.modelAccounts.setKey(
      `${base}-team`,
      account.revision,
      team.groupId,
      provider,
      fake.key(`${base}-team`),
    )
    const second = prompt(run, STRESS.reply, step, " team")
    const seen = await send(run, conversationId, second, failures)
    const { view: keyed } = await settled(
      run,
      conversationId,
      seen,
      second,
      "completed",
      failures,
    )
    if (!keyed) return
    expectFacts(
      facts(keyed, second),
      {
        payerKind: "team",
        payerId: team.groupId,
        payerFallback: false,
        profileId: saved.profileId,
      },
      "a turn after the team got its key",
    )
    expectFacts(
      facts(keyed, first),
      { payerKind: "organization", payerId: root.id, payerFallback: true },
      "the earlier turn, read after the team got its key",
    )

    const moved = await refusal(run.client.conversation.setModel(conversationId, model))
    if (moved !== "profile_not_usable")
      failures.push(`the person changing a team chat's model answered ${moved}`)

    const teamAccount = await admin.modelAccounts.get(team.groupId)
    await admin.modelAccounts.clearKey(
      `${base}-team-clear`,
      teamAccount.revision,
      team.groupId,
      provider,
    )
    teamKeyed = false
    const rootAccount = await admin.modelAccounts.get(root.id)
    await admin.modelAccounts.clearKey(
      `${base}-root-clear`,
      rootAccount.revision,
      root.id,
      provider,
    )
    const missing = prompt(run, STRESS.reply, step, " missing")
    const dock = page.locator(css.focusedPane)
    await dock.locator("textarea").fill(missing)
    await dock.getByRole(...composerControls.send).click({ timeout: 10_000 })
    const unsent = await waitFor(
      async () => (await dock.locator(css.unsent).count()) > 0,
      15_000,
    )
    if (!unsent)
      failures.push("a message with no model key anywhere was not shown as not sent")
    const after = await readWithReviews(run.client, conversationId)
    if (after.messages.some((each) => each.userText === missing))
      failures.push("a message with no model key anywhere was saved as a turn")
  } finally {
    if (teamKeyed)
      await admin.modelAccounts
        .get(made.teamId)
        .then((account) =>
          admin.modelAccounts.clearKey(
            `${base}-team-cleanup`,
            account.revision,
            made.teamId,
            provider,
          ),
        )
        .catch((error) => failures.push(`the team's key was not cleared: ${error}`))
    if (made.rootId)
      await organizationPays(run, admin, made.rootId).catch((error) =>
        failures.push(`the organization's key was not restored: ${error}`),
      )
    await page.keyboard.press(keys.escape).catch(() => {})
    if (made.channelId) {
      const { owners } = await run.client.channels
        .ownerChoices()
        .catch(() => ({ owners: [] }))
      const person = owners.find((each) => each.owner.kind === "person")
      if (person)
        await run.client.channels
          .transfer({
            requestId: `${made.channelId}-pf-back`,
            channelId: made.channelId,
            to: person.owner,
          })
          .catch((error) =>
            failures.push(`moving the project back: ${error.code ?? error}`),
          )
    }
    if (made.profileId) {
      const { revision } = await admin.team.profiles().catch(() => ({ revision: 0 }))
      await admin.team
        .removeProfile(revision, made.profileId)
        .catch((error) => failures.push(`removing the profile: ${error.code ?? error}`))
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
        .catch((error) => failures.push(`deleting the team: ${error.code ?? error}`))
    }
    admin.close()
    await backToMain(run)
  }
}
