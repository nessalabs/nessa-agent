/**
 * A group with two people in it, for the group steps (`stress-steps/group*.mjs`):
 * the owner, an organization admin in the root group only, makes a group
 * under the root and issues two people, each with their own credential and
 * client, and puts both in it. The owner is never in it: an admin cannot put
 * themselves in a group.
 *
 * The organization holds a model key for the stack's agent, so the group's
 * chats have a payer (`organizationPays`).
 *
 * `close()` gives every channel the group still owns to the first person, so
 * the group owns nothing, removes its profiles, deletes the group and closes
 * every client.
 */
import { CannotRun } from "./cli.mjs"
import { connectApp, connectClient } from "./gateway-stack.mjs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { INSTANCE } from "./stress-shared.mjs"

export async function groupWithPeople(run, step, tag) {
  const admin = await connectClient(run.stack.gateway, INSTANCE)
  const people = []
  const channels = []
  let groupId
  let profileId
  const profiles = []
  const close = async () => {
    try {
      if (groupId) {
        for (const channelId of channels)
          await people[0]?.client.channels
            .transfer({
              requestId: `${channelId}-back`,
              channelId,
              to: { kind: "person", id: people[0].principalId },
            })
            .catch(() => {})
        for (const each of [profileId, ...profiles].filter(Boolean)) {
          const { revision } = await admin.team.profiles(groupId)
          await admin.team.removeProfile(revision, each).catch(() => {})
        }
        const { revision } = await admin.groups.list()
        await admin.groups.delete(revision, groupId).catch(() => {})
      }
    } finally {
      admin.close()
      for (const person of people) person.client.close()
    }
  }
  try {
    const base = `stress-${tag}${step.index}-s${run.knobs.seed}`
    const { organizationId, gatewayId } = await admin.auth.session()
    const listed = await admin.groups.list()
    const root = listed.groups.find((each) => each.parentId == null)
    if (!root) throw new CannotRun("the registry lists no root group")
    await organizationPays(run, admin, root.id)
    const made = await admin.groups.create(listed.revision, root.id, `${base} team`)
    groupId = made.groupId
    for (const name of ["a", "b"]) {
      const principalId = `${base}-${name}`
      const membershipId = `${principalId}-membership`
      const displayName = `${name === "a" ? "Avery" : "Blake"} ${step.index ?? 0}`
      const issued = await admin.credentials.issue({
        principal: { id: principalId, kind: "human", displayName },
        membership: {
          id: membershipId,
          principalId,
          organizationId,
          role: "member",
          state: "active",
        },
        expiresAt: null,
        grants: ["server.read", "conversation.read", "conversation.write"].map(
          (action) => ({
            action,
            resource: { organizationId, id: gatewayId },
          }),
        ),
      })
      if (typeof issued.secret !== "string")
        throw new CannotRun(`${principalId} was issued no secret to connect with`)
      // Issuing a credential moves the registry's revision too.
      const { revision } = await admin.groups.list()
      await admin.groups.addMember(revision, groupId, membershipId)
      const client = await connectApp(
        run.stack.gateway,
        `${INSTANCE}-${base}-${name}`,
        issued.secret,
      )
      people.push({
        principalId,
        displayName,
        membershipId,
        client,
        secret: issued.secret,
      })
    }
    const model = (await readWithReviews(run.client, run.main.id)).runtime?.model
    if (!model) throw new CannotRun("the main conversation names no model for a channel")
    const owner = { kind: "group", id: groupId }
    const profile = async () => {
      if (profileId) return profileId
      const { revision } = await admin.team.profiles(groupId)
      const saved = await admin.team.saveProfile(revision, {
        ownerId: groupId,
        name: `${base} profile`,
        agent: run.stack.agent,
        model,
      })
      profileId = saved.profileId
      return profileId
    }
    return {
      admin,
      groupId,
      owner,
      people,
      /** A channel the group owns, made by `person`. */
      async channel(person, name) {
        const made = await person.client.channels.create({
          requestId: `${base}-${name}`,
          name: `${base} ${name}`,
          agent: run.stack.agent,
          model,
          coordinator: false,
          owner,
        })
        channels.push(made.channelId)
        return made
      },
      profile,
      /** Remove `id`, a profile the step saved for the group, on close. */
      removesOnClose(id) {
        profiles.push(id)
      },
      async bind(person, conversationId) {
        await person.client.team.setProfile(conversationId, await profile())
      },
      close,
    }
  } catch (error) {
    await close()
    throw error
  }
}

const PROVIDERS = { claude: "anthropic", codex: "openai" }

/**
 * Give the organization a key for the stack agent's provider, unless it holds
 * one: a team turn with no payer is refused model_account_missing.
 */
export async function organizationPays(run, admin, rootId) {
  const provider = PROVIDERS[run.stack.agent]
  if (!provider) return
  const fake = run.stack.fixtures?.modelProvider
  if (!fake)
    throw new CannotRun("a team chat needs the modelProvider fixture for its payer")
  for (let attempt = 0; attempt < 3; attempt += 1) {
    const account = await admin.modelAccounts.get(rootId)
    if (account.keys.includes(provider)) return
    const answer = await refusal(
      admin.modelAccounts.setKey(
        `stress-org-key-${provider}-${account.revision}`,
        account.revision,
        rootId,
        provider,
        fake.key(`stress-org-${provider}`),
      ),
    )
    if (answer === "allowed") return
    if (answer !== "revision_conflict")
      throw new Error(`the organization's model key was refused: ${answer}`)
  }
  throw new CannotRun("the organization's model key kept moving")
}

/** The run, read and written through `person`'s own client. */
export const as = (run, person) => ({ ...run, client: person.client })

/** The code a refused request was refused with. */
export const refusal = (promise) =>
  promise.then(
    () => "allowed",
    (error) => {
      for (let each = error; each; each = each.cause) if (each.code) return each.code
      return String(error)
    },
  )
