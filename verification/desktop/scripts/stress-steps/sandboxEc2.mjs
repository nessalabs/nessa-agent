import { waitFor } from "../lib/gateway-stack.mjs"
import { startEc2SandboxHost } from "../lib/local-sandbox-host.mjs"

export const plan = {
  knob: "sandboxEc2s",
  default: 1,
  what: "a team chat's sandbox on the EC2 provider against a fake EC2 API: racing creates under a lagging listing make one instance, a lost answer is uncertain and settles, stop and start, snapshot through the runner, restore to the next generation, destroy, and a retired key refused even when EC2 forgot its token",
  after: 355,
  needs: ["ec2Host"],
  make: (knobs) =>
    Array.from({ length: knobs.sandboxEc2s }, (_, slot) => ({
      kind: "sandboxEc2",
      slot,
    })),
}

const DEPLOYMENT = "stress-ec2"

function conversation(slot, chat) {
  return `5b0c${chat}000-0000-4000-8000-${String(slot).padStart(12, "0")}`
}

async function settles(host, fields, wanted) {
  let last
  await waitFor(async () => {
    last = (await host.call("state", fields)).ok
    return wanted.includes(last)
  }, 15_000)
  return last
}

export default async function sandboxEc2Step(run, step, failures) {
  const say = (message) => failures.push(`sandboxEc2: ${message}`)
  const fixture = run?.fixtures?.ec2Host
  const own = fixture ? null : await startEc2SandboxHost()
  const host = fixture ?? own
  await host.exclusive(() => play(host, step, say))
  if (own) await own.close()
}

async function play(host, step, say) {
  const g1 = {
    conversation: conversation(step.slot, "e"),
    deployment: DEPLOYMENT,
    generation: 1,
  }
  const g2 = { ...g1, generation: 2 }
  const lost = { ...g1, conversation: conversation(step.slot, "f") }
  const ours = async () =>
    ((await host.call("instances")).ok ?? []).filter((instance) =>
      [g1.conversation, lost.conversation].some((chat) =>
        instance.name?.startsWith(`sbx-${chat}`),
      ),
    )
  const live = (instances) =>
    instances.filter(
      (instance) => !["shutting-down", "terminated"].includes(instance.state),
    )
  try {
    await host.call("fault", { lag: 3 })
    const raced = (await host.call("race", { ...g1, count: 4 })).ok ?? []
    await host.call("fault", { lag: 0 })
    const answers = new Set(raced.map((answer) => answer.instance))
    if (raced.length !== 4 || answers.size !== 1 || answers.has(undefined))
      say(`racing creates did not agree on one instance: ${JSON.stringify(raced)}`)
    const made = await ours()
    if (made.length !== 1)
      say(`racing creates made ${made.length} instances: ${JSON.stringify(made)}`)
    const g1Name = made[0]?.name
    if (made[0]?.token !== g1Name)
      say(`the client token is not the key's name: ${JSON.stringify(made[0])}`)
    if (JSON.stringify(made[0]?.tags ?? {}).includes("nsb1."))
      say("the bootstrap token was written into the instance's tags")

    await host.call("fault", { loseNext: true })
    const uncertain = await host.call("create", lost)
    if (!uncertain.error?.startsWith("uncertain:"))
      say(`a lost answer was not uncertain: ${JSON.stringify(uncertain)}`)
    if (!["starting", "running"].includes((await host.call("state", lost)).ok))
      say("state did not tell the truth after a lost answer")
    const retried = await host.call("create", lost)
    const lostName = retried.ok?.name
    const afterRetry = (await ours()).filter((instance) => instance.name === lostName)
    if (afterRetry.length !== 1 || afterRetry[0].id !== retried.ok?.instance)
      say(
        `a retry after a lost answer did not answer its one instance: ${JSON.stringify([retried, afterRetry])}`,
      )

    if ((await settles(host, g1, ["running"])) !== "running") say("g1 never ran")
    const environment = (await host.call("environment", g1)).ok
    if (!environment?.bootstrapDelivered)
      say(`the runner did not get its bootstrap token: ${JSON.stringify(environment)}`)
    if (!environment?.names?.includes("NESSA_RUNNER_EGRESS"))
      say("the runner did not get its egress rules")
    await host.call("write", { ...g1, path: "work.txt", text: "turn one" })
    const digest = (await host.call("digest", g1)).ok

    await host.call("stop", g1)
    if ((await settles(host, g1, ["stopped"])) !== "stopped")
      say("g1's stop never settled")
    await host.call("start", g1)
    if ((await settles(host, g1, ["running"])) !== "running")
      say("g1 did not start again")
    if ((await host.call("digest", g1)).ok !== digest) say("a start lost g1's disk")

    const shot = await host.call("snapshot", g1)
    if (!shot.ok) say(`snapshot failed: ${shot.error}`)
    const restored = await host.call("restore", { ...g2, snapshot: shot.ok })
    if (!restored.ok) say(`restore failed: ${restored.error}`)
    if ((await settles(host, g2, ["running"])) !== "running") say("g2 never ran")
    if ((await host.call("digest", g2)).ok !== digest)
      say("g2 does not hold the snapshotted work")
    await host.call("stop", g1)
    await settles(host, g1, ["stopped"])
    if ((await host.call("state", g2)).ok !== "running") say("stopping g1 touched g2")

    const destroy = async (fields) => {
      const destroyed = await host.call("destroy", fields)
      if (destroyed.ok !== "Confirmed")
        say(`destroy answered ${JSON.stringify(destroyed)}`)
    }
    const named = async (name) =>
      (await ours()).filter((instance) => instance.name === name)
    await destroy(g1)
    await destroy(lost)
    const retired = await host.call("create", g1)
    if (retired.error !== "refused:KeyRetired")
      say(`a destroyed key was not refused: ${JSON.stringify(retired)}`)
    await host.call("fault", { hide: g1Name })
    const unlisted = await host.call("create", g1)
    if (unlisted.error !== "refused:KeyRetired" || (await named(g1Name)).length !== 1)
      say(
        `a destroyed key whose instance was not listed was not refused by its token: ${JSON.stringify(unlisted)}`,
      )
    await host.call("fault", { forgetTokens: true })
    await destroy(g2)
    await host.call("fault", { hide: restored.ok?.name })
    const late = await host.call("create", g2)
    await host.call("fault", { forgetTokens: false })
    if (late.error !== "refused:KeyRetired")
      say(`a create that landed after the destroy was answered: ${JSON.stringify(late)}`)
    if ((await named(restored.ok?.name)).length !== 2)
      say("the create that landed after the destroy never reached EC2")
    const left = live(await ours())
    if (left.length) say(`instances outlived their destroy: ${JSON.stringify(left)}`)
    const listed = await host.call("listDeployment", { deployment: DEPLOYMENT })
    if (
      (listed.ok ?? []).some((entry) =>
        [g1Name, restored.ok?.name, lostName].includes(entry.name),
      )
    )
      say(`destroyed instances are still listed: ${JSON.stringify(listed.ok)}`)
    await host.call("deleteSnapshot", { snapshot: shot.ok })
  } catch (error) {
    say(error.message)
  }
}
