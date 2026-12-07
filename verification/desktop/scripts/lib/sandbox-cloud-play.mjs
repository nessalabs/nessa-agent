import { waitFor } from "./gateway-stack.mjs"
import { startFakeCloudHost } from "./local-sandbox-host.mjs"

function conversation(cloud, slot, chat) {
  return `${cloud.chats}${chat}000-0000-4000-8000-${String(slot).padStart(12, "0")}`
}

export async function lateCreateIsUndone({ host, g2, restored, named, destroy, say }) {
  await host.call("fault", { forgetTokens: true })
  await destroy(g2)
  await host.call("fault", { hide: restored.ok?.name })
  const late = await host.call("create", g2)
  await host.call("fault", { forgetTokens: false })
  if (late.error !== "refused:KeyRetired")
    say(`a create that landed after the destroy was answered: ${JSON.stringify(late)}`)
  if ((await named(restored.ok?.name)).length !== 2)
    say("the create that landed after the destroy never reached the cloud")
}

export async function deletingReadsGone({ host, g2, restored, named, destroy, say }) {
  await host.call("fault", { deletionPolls: 1000 })
  const pending = await host.call("destroy", g2)
  if (pending.ok !== "Uncertain")
    say(`a destroy whose deletion is still pending answered ${JSON.stringify(pending)}`)
  if ((await host.call("state", g2)).ok !== "gone")
    say("a sandbox being deleted did not read gone")
  const refused = await host.call("create", g2)
  if (refused.error !== "refused:KeyRetired")
    say(`a key being deleted was not refused: ${JSON.stringify(refused)}`)
  if ((await named(restored.ok?.name)).length !== 1)
    say("a create of a key being deleted reached the cloud")
  await host.call("fault", { deletionPolls: 0 })
  await destroy(g2)

  const g3 = { ...g2, generation: 3 }
  const made = (await host.call("create", g3)).ok?.name
  await host.call("fault", { refusedDeletes: 1 })
  const refusedDelete = await host.call("destroy", g3)
  await host.call("fault", { refusedDeletes: 0 })
  if (refusedDelete.ok === "Confirmed")
    say("a destroy whose delete Boat refused answered confirmed")
  if ((await host.call("state", g3)).ok !== "gone")
    say("a key whose delete Boat refused did not read gone")
  if ((await named(made)).length !== 1)
    say("a sandbox whose delete Boat refused is not left to the sweep")
  const swept = await host.call("leaderSweep", {
    conversation: g3.conversation,
    deployment: g3.deployment,
  })
  if (!swept.ok?.destroyed?.includes(made))
    say(
      `the sweep did not destroy a sandbox whose delete was refused: ${JSON.stringify(swept)}`,
    )
  if ((await named(made)).length) say("the swept sandbox is still at Boat")
}

async function settles(host, fields, wanted) {
  let last
  await waitFor(async () => {
    last = (await host.call("state", fields)).ok
    return wanted.includes(last)
  }, 15_000)
  return last
}

export function cloudSandboxStep(cloud) {
  return async function step(run, step, failures) {
    const say = (message) => failures.push(`${cloud.step}: ${message}`)
    const fixture = run?.fixtures?.[cloud.fixture]
    const own = fixture ? null : await startFakeCloudHost(cloud.fake)
    const host = fixture ?? own
    await host.exclusive(async () => {
      await play(host, step, say, cloud)
      await lostRunner(host, step, say, cloud)
    })
    if (own) await own.close()
  }
}

async function play(host, step, say, cloud) {
  const g1 = {
    conversation: conversation(cloud, step.slot, "e"),
    deployment: cloud.deployment,
    generation: 1,
  }
  const g2 = { ...g1, generation: 2 }
  const lost = { ...g1, conversation: conversation(cloud, step.slot, "f") }
  const ours = async () =>
    ((await host.call("instances")).ok ?? []).filter((instance) =>
      [g1.conversation, lost.conversation].some((chat) =>
        instance.name?.startsWith(`sbx-${chat}`),
      ),
    )
  const live = (instances) => instances.filter((instance) => !instance.gone)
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
    const before = (await named(g1Name)).length
    await host.call("fault", { hide: g1Name })
    const unlisted = await host.call("create", g1)
    if (
      unlisted.error !== "refused:KeyRetired" ||
      (await named(g1Name)).length !== before
    )
      say(
        `a destroyed key whose sandbox was not listed was not refused by its key: ${JSON.stringify(unlisted)}`,
      )
    await cloud.retiredStaysRetired({ host, g2, restored, named, destroy, say })
    const left = live(await ours())
    if (left.length) say(`instances outlived their destroy: ${JSON.stringify(left)}`)
    const listed = await host.call("listDeployment", { deployment: cloud.deployment })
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

async function lostRunner(host, step, say, cloud) {
  const chat = {
    conversation: conversation(cloud, step.slot, "a"),
    deployment: cloud.deployment,
  }
  const at = (generation) => ({ ...chat, generation })
  const leader = async (op, fields = {}) => {
    const answered = await host.call(op, { ...chat, ...fields })
    if (answered.error) throw new Error(`${op}: ${answered.error}`)
    return answered.ok
  }
  const record = () => leader("leaderRecord")
  const sweptUntil = async (state) => {
    let last
    await waitFor(async () => {
      await leader("leaderSweep")
      last = await record()
      return last.state === state
    }, 15_000)
    return last
  }
  const wake = async (generation) => {
    const woken = await leader("leaderWake")
    if (woken.generation !== generation)
      say(`the wake made generation ${woken.generation}, not ${generation}`)
    if ((await settles(host, at(generation), ["running"])) !== "running")
      say(`generation ${generation} never ran`)
  }
  try {
    await wake(1)
    await leader("leaderHello")
    await host.call("write", { ...at(1), path: "work.txt", text: "kept by the sleep" })
    const kept = (await host.call("digest", at(1))).ok
    const snapshot = await leader("leaderSleep")
    await sweptUntil("asleep")

    await wake(2)
    await leader("leaderHello")
    await host.call("write", { ...at(2), path: "work.txt", text: "lost with the runner" })
    await leader("leaderLosesRunner")
    const refused = await host.call("snapshot", at(2))
    if (!refused.error?.startsWith("unavailable:"))
      say(`a lost runner's disk was snapshotted: ${JSON.stringify(refused)}`)

    await leader("leaderWaits", { millis: 120_000 })
    const early = await leader("leaderSweep")
    if (
      early.abandoned.length ||
      early.failed.length ||
      (await record()).state !== "awake"
    )
      say(`a runner gone two minutes was given up: ${JSON.stringify(early)}`)

    await leader("leaderWaits", { millis: 200_000 })
    const swept = await leader("leaderSweep")
    if (swept.abandoned.length !== 1 || swept.failed.length)
      say(`the lost runner's generation was not given up: ${JSON.stringify(swept)}`)
    const stopping = await record()
    if (stopping.state !== "stopping" || stopping.snapshot !== snapshot)
      say(`the give-up did not keep the last snapshot: ${JSON.stringify(stopping)}`)
    if (!(await leader("leaderActions")).includes("RunnerGivenUp"))
      say("the give-up was not audited")
    if ((await settles(host, at(2), ["stopped"])) !== "stopped")
      say("the given-up instance kept running")
    const asleep = await sweptUntil("asleep")
    if (asleep.snapshot !== snapshot) say("settling replaced the kept snapshot")

    await wake(3)
    if ((await host.call("digest", at(3))).ok !== kept)
      say("the next generation does not hold the last snapshot's work")
  } catch (error) {
    say(error.message)
  } finally {
    for (const generation of [1, 2, 3]) await host.call("destroy", at(generation))
  }
}
