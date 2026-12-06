import catalog from "../../../../crates/nessa-sdk/data/models.json" with { type: "json" }
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { randomUUID } from "node:crypto"
import { as, groupWithPeople, organizationPays, refusal } from "../lib/stress-groups.mjs"
import { prompt, settled } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "payerFixed",
  default: 1,
  needs: ["modelProvider"],
  what: "a team turn runs on its profile's model and its payer is fixed when it starts: a chat made on another model is moved to the profile's before its turn, a team with no key is paid by the organization as a fallback, the next turn after the admin gives the team a key is paid by the team while the earlier turn still shows the organization, a member cannot change the team chat's model, and with no key anywhere the turn is refused model_account_missing",
  after: 356,
}

const PROVIDERS = { claude: "anthropic", codex: "openai" }

const facts = (view, text) =>
  view.messages.find((each) => each.userText === text)?.turnFacts

export default async function payerFixedStep(run, step, failures) {
  const provider = PROVIDERS[run.stack.agent]
  if (!provider) return
  const fake = run.stack.fixtures.modelProvider
  const group = await groupWithPeople(run, step, "pf")
  const admin = group.admin
  const [member] = group.people
  const tag = `stress-pf${step.index ?? 0}-${randomUUID()}`
  let rootId
  let teamKeyed = false
  try {
    const listed = await admin.groups.list()
    rootId = listed.groups.find((each) => each.parentId == null).id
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
    const { revision } = await admin.team.profiles(group.groupId)
    const { profileId } = await admin.team.saveProfile(revision, {
      ownerId: group.groupId,
      name: `${tag} profile`,
      agent: run.stack.agent,
      model: other.modelId,
    })
    group.removesOnClose(profileId)
    const channel = await group.channel(member, "payer")
    const conversationId = randomUUID()
    await member.client.conversation.create({
      conversationId,
      agent: run.stack.agent,
      model,
      channelId: channel.channelId,
    })
    await member.client.team.setProfile(conversationId, profileId)
    const send = (text) =>
      refusal(
        member.client.conversation.submit(
          member.client.conversation.prepare(conversationId, text),
        ),
      )
    const turn = async (text) => {
      const answered = await send(text)
      if (answered !== "allowed") {
        failures.push(`a team turn answered ${answered}`)
        return null
      }
      const { view } = await settled(
        as(run, member),
        conversationId,
        new Set(),
        text,
        "completed",
        failures,
      )
      return view
    }

    const first = prompt(run, STRESS.reply, step, " fallback")
    const fallback = await turn(first)
    if (!fallback) return
    if (fallback.runtime?.model !== other.modelId)
      failures.push(
        `a team chat made on ${model} ran its turn on ${fallback.runtime?.model}, not its profile's ${other.modelId}`,
      )
    const firstFacts = facts(fallback, first)
    const expectFacts = (got, want, what) => {
      const keys = Object.keys(want)
      if (!got || keys.some((key) => got[key] !== want[key]))
        failures.push(
          `${what} carries facts ${JSON.stringify(got)}, not ${JSON.stringify(want)}`,
        )
    }
    expectFacts(
      firstFacts,
      {
        initiatorId: member.principalId,
        owningGroupId: group.groupId,
        payerKind: "organization",
        payerId: rootId,
        payerFallback: true,
        profileId,
      },
      "a turn of a team with no key",
    )

    const account = await admin.modelAccounts.get(group.groupId)
    teamKeyed = true
    await admin.modelAccounts.setKey(
      `${tag}-team`,
      account.revision,
      group.groupId,
      provider,
      fake.key(`${tag}-team`),
    )
    const second = prompt(run, STRESS.reply, step, " team")
    const keyed = await turn(second)
    if (!keyed) return
    expectFacts(
      facts(keyed, second),
      { payerKind: "team", payerId: group.groupId, payerFallback: false, profileId },
      "a turn after the team got its key",
    )
    expectFacts(
      facts(keyed, first),
      { payerKind: "organization", payerId: rootId, payerFallback: true },
      "the earlier turn, read after the team got its key",
    )

    const moved = await refusal(
      member.client.conversation.setModel(conversationId, model),
    )
    if (moved !== "profile_not_usable")
      failures.push(`a member changing a team chat's model answered ${moved}`)

    const teamAccount = await admin.modelAccounts.get(group.groupId)
    await admin.modelAccounts.clearKey(
      `${tag}-team-clear`,
      teamAccount.revision,
      group.groupId,
      provider,
    )
    teamKeyed = false
    const rootAccount = await admin.modelAccounts.get(rootId)
    await admin.modelAccounts.clearKey(
      `${tag}-root-clear`,
      rootAccount.revision,
      rootId,
      provider,
    )
    const missing = await send(prompt(run, STRESS.reply, step, " missing"))
    if (missing !== "model_account_missing")
      failures.push(`a team turn with no key anywhere answered ${missing}`)
  } finally {
    if (teamKeyed)
      await admin.modelAccounts
        .get(group.groupId)
        .then((account) =>
          admin.modelAccounts.clearKey(
            `${tag}-team-cleanup`,
            account.revision,
            group.groupId,
            provider,
          ),
        )
        .catch((error) => failures.push(`the team's key was not cleared: ${error}`))
    if (rootId)
      await organizationPays(run, admin, rootId).catch((error) =>
        failures.push(`the organization's key was not restored: ${error}`),
      )
    await group.close()
  }
}
