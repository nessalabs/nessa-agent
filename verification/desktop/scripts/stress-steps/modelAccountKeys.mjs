import { randomUUID } from "node:crypto"
import { connectClient } from "../lib/gateway-stack.mjs"
import { refusal } from "../lib/stress-groups.mjs"
import { INSTANCE } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "modelAccountKeys",
  default: 1,
  needs: ["modelProvider"],
  what: "an organization admin gives a team a model provider key over the wire: a key the provider refuses on the probe is refused model_key_rejected and nothing is saved, an accepted key is saved at the revision read and the team's account lists the provider and falls back to the organization only for a provider the organization holds a key for, the team cannot be deleted while it holds a key, a retry answers its first result, the same request id with another key is refused, a change from an older revision is refused revision_conflict, a group that does not exist is refused group_not_found, and clearing the key leaves the account empty",
  after: 354,
}

export default async function modelAccountKeysStep(run, step, failures) {
  const provider = run.stack.fixtures.modelProvider
  const admin = await connectClient(run.stack.gateway, INSTANCE)
  const tag = `stress-keys${step.index ?? 0}-${randomUUID()}`
  let team
  try {
    const listed = await admin.groups.list()
    const root = listed.groups.find((group) => !group.parentId)
    team = (await admin.groups.create(listed.revision, root.id, `${tag} team`)).groupId
    const organization = await admin.modelAccounts.get(root.id)
    const before = await admin.modelAccounts.get(team)
    if (
      before.keys.length ||
      before.fallsBackToOrganization !== organization.keys.length > 0
    )
      failures.push(
        `a new team's model account reads ${JSON.stringify(before)} beside the organization's ${JSON.stringify(organization)}`,
      )
    const refused = provider.key(`${tag}-refused`)
    provider.revoke(refused)
    const rejected = await refusal(
      admin.modelAccounts.setKey(
        `${tag}-bad`,
        before.revision,
        team,
        "anthropic",
        refused,
      ),
    )
    if (rejected !== "model_key_rejected")
      failures.push(`a key the provider refuses answered ${rejected}`)
    const unchanged = await admin.modelAccounts.get(team)
    if (unchanged.revision !== before.revision || unchanged.keys.length)
      failures.push("a refused key changed the team's model account")
    const key = provider.key(`${tag}-team`)
    const set = await admin.modelAccounts.setKey(
      `${tag}-set`,
      before.revision,
      team,
      "anthropic",
      key,
    )
    if (!set.applied || set.revision !== before.revision + 1)
      failures.push(`modelAccount.setKey answered ${JSON.stringify(set)}`)
    const retried = await admin.modelAccounts.setKey(
      `${tag}-set`,
      before.revision,
      team,
      "anthropic",
      key,
    )
    if (retried.applied || retried.revision !== set.revision)
      failures.push(`a retried setKey answered ${JSON.stringify(retried)}`)
    const reused = await refusal(
      admin.modelAccounts.setKey(
        `${tag}-set`,
        set.revision,
        team,
        "anthropic",
        provider.key(`${tag}-other`),
      ),
    )
    if (reused !== "invalid_request")
      failures.push(`a request id reused with another key answered ${reused}`)
    const stale = await refusal(
      admin.modelAccounts.setKey(`${tag}-stale`, before.revision, team, "openai", key),
    )
    if (stale !== "revision_conflict")
      failures.push(`a setKey from an older revision answered ${stale}`)
    const nobody = await refusal(admin.modelAccounts.get(`grp-${tag}`))
    if (nobody !== "group_not_found")
      failures.push(`modelAccount.get for an unknown group answered ${nobody}`)
    const held = await admin.modelAccounts.get(team)
    if (
      held.keys.join() !== "anthropic" ||
      held.fallsBackToOrganization !== organization.keys.includes("openai")
    )
      failures.push(`the team's model account reads ${JSON.stringify(held)}`)
    const kept = await refusal(
      admin.groups.list().then(({ revision }) => admin.groups.delete(revision, team)),
    )
    if (kept !== "group_owns_resources")
      failures.push(`deleting a team that holds a model key answered ${kept}`)
    const cleared = await admin.modelAccounts.clearKey(
      `${tag}-clear`,
      held.revision,
      team,
      "anthropic",
    )
    if (!cleared.applied || cleared.revision !== held.revision + 1)
      failures.push(`modelAccount.clearKey answered ${JSON.stringify(cleared)}`)
    const after = await admin.modelAccounts.get(team)
    if (after.keys.length)
      failures.push(`a cleared key is still listed: ${JSON.stringify(after)}`)
  } finally {
    if (team) {
      const { revision } = await admin.groups.list()
      await admin.groups
        .delete(revision, team)
        .catch((error) => failures.push(`deleting the stress team failed: ${error}`))
    }
    admin.close()
  }
}
