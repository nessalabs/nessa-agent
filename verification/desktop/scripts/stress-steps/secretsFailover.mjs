import { randomUUID } from "node:crypto"
import { refusal } from "../lib/stress-groups.mjs"

export const pair = { needs: ["modelProvider"] }

export default async function secretsFailoverStep(pair, step, failures) {
  const before = failures.length
  const provider = pair.fixtures.modelProvider
  const tag = `stress-secrets${step.index ?? 0}-${randomUUID()}`
  const leader = await pair.leader()
  const follower = pair.replicas.find((each) => each !== leader && each.running())
  if (!follower) {
    failures.push("secretsFailover: no replica is waiting beside the leader")
    return false
  }
  const admin = await pair.connect(leader)
  let team
  let successor
  try {
    const listed = await admin.groups.list()
    const root = listed.groups.find((group) => !group.parentId)
    team = (await admin.groups.create(listed.revision, root.id, `${tag} team`)).groupId
    const empty = await admin.modelAccounts.get(team)
    const key = provider.key(`${tag}-team`)

    await pair.kms.down()
    const outage = await refusal(
      admin.modelAccounts.setKey(`${tag}-outage`, empty.revision, team, "anthropic", key),
    )
    if (outage !== "model_account_store_unavailable")
      failures.push(
        `secretsFailover: a key saved while the key service is down answered ${outage}`,
      )
    const untouched = await admin.modelAccounts.get(team)
    if (untouched.revision !== empty.revision || untouched.keys.length)
      failures.push(
        `secretsFailover: a save the key service refused changed the account: ${JSON.stringify(untouched)}`,
      )
    await pair.kms.up()

    const calls = await pair.kms.calls()
    const set = await admin.modelAccounts.setKey(
      `${tag}-set`,
      untouched.revision,
      team,
      "anthropic",
      key,
    )
    if (!set.applied)
      failures.push(`secretsFailover: setKey answered ${JSON.stringify(set)}`)
    if (!((await pair.kms.calls()) > calls))
      failures.push("secretsFailover: saving a key did not reach the key service")

    for (const [what, changed] of [
      ["no key service", { NESSA_KMS_KEY_ID: undefined }],
      ["a key the key service does not know", { NESSA_KMS_KEY_ID: "alias/mistyped" }],
    ]) {
      const unfit = await pair.start("unfit", changed)
      if (!(await unfit.exited(15_000))) {
        failures.push(
          `secretsFailover: a replica with ${what} stood by instead of refusing to start`,
        )
        await unfit.stop()
      } else if (!unfit.describe().includes("key service"))
        failures.push(
          `secretsFailover: a replica with ${what} did not say why it stopped:\n${unfit.describe()}`,
        )
    }

    const epoch = leader.epoch()
    admin.close()
    leader.kill()
    await leader.exited(5_000)
    const next = await pair.leader(30_000 + pair.ttlMs * 4).catch((error) => {
      failures.push(`secretsFailover: ${error.message}`)
      return null
    })
    if (!next) return false
    if (!(next.epoch() > epoch))
      failures.push(
        `secretsFailover: the new leader's epoch ${next.epoch()} is not above ${epoch}`,
      )
    await pair.start(leader.slot)
    successor = await pair.connect(next)
    const held = await successor.modelAccounts.get(team)
    if (held.keys.join() !== "anthropic")
      failures.push(
        `secretsFailover: the new leader lists ${JSON.stringify(held.keys)} for the team`,
      )
    const opened = await pair.kms.calls()
    const cleared = await successor.modelAccounts
      .clearKey(`${tag}-clear`, held.revision, team, "anthropic")
      .catch((error) => ({ refused: String(error?.code ?? error?.message ?? error) }))
    if (!cleared.applied)
      failures.push(
        `secretsFailover: the new leader could not open and remove the key the old leader sealed: ${JSON.stringify(cleared)}`,
      )
    if (!((await pair.kms.calls()) > opened))
      failures.push(
        "secretsFailover: the new leader removed a key without opening the row the old leader sealed",
      )
    const after = await successor.modelAccounts.get(team)
    if (after.keys.length)
      failures.push(
        `secretsFailover: a cleared key is still listed: ${JSON.stringify(after)}`,
      )
    step.evidence = { keyServiceCalls: await pair.kms.calls() }
  } finally {
    await pair.kms.up().catch(() => {})
    const client = successor ?? admin
    if (team && (successor || leader.running())) {
      const { revision } = await client.groups.list()
      await client.groups
        .delete(revision, team)
        .catch((error) =>
          failures.push(`secretsFailover: deleting the stress team failed: ${error}`),
        )
    }
    client.close()
  }
  return failures.length === before
}
