export default {
  kind: "runnerZombie",
  needs: ["sandboxRunners"],
  weight: 1,
  async apply(world) {
    const sandbox = world.fixtures.sandboxRunners
    const before = await sandbox.settle(world.pair, "before a zombie runner")
    process.kill(before.runner, "SIGSTOP")
    const resume = () => {
      try {
        process.kill(before.runner, "SIGCONT")
      } catch (error) {
        if (error.code !== "ESRCH") throw error
      }
    }
    const change = async () => {
      const leader = await world.pair.leader()
      const epoch = leader.epoch()
      leader.kill()
      await leader.exited(5_000)
      const next = await world.pair.leader(30_000 + world.pair.ttlMs * 4)
      await world.pair.start(leader.slot)
      return { epoch, nextEpoch: next.epoch() }
    }
    const changed = await change().catch((error) => ({ error }))
    resume()
    if (changed.error) throw changed.error
    const after = await sandbox.settle(world.pair, "after a zombie runner")
    if (after.generation < before.generation)
      throw new Error(
        `the chat fell from generation ${before.generation} to ${after.generation}`,
      )
    if ((after.runner === before.runner) !== (after.generation === before.generation))
      throw new Error(
        `runner ${before.runner} of generation ${before.generation} came back and the chat runs on runner ${after.runner} of generation ${after.generation}`,
      )
    return {
      stopped: before.runner,
      adopted: after.runner === before.runner,
      ...changed,
      generation: before.generation,
      next: after.generation,
    }
  },
}
