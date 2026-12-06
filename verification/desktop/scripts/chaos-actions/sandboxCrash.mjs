export default {
  kind: "sandboxCrash",
  needs: ["sandboxRunners"],
  weight: 1,
  async apply(world) {
    const sandbox = world.fixtures.sandboxRunners
    const before = await sandbox.settle(world.pair, "before a crash")
    process.kill(before.runner, "SIGKILL")
    const after = await sandbox.settle(world.pair, "after a crash")
    if (!(after.generation > before.generation) || after.runner === before.runner)
      throw new Error(
        `after runner ${before.runner} of generation ${before.generation} was killed the chat runs on runner ${after.runner} of generation ${after.generation}`,
      )
    return {
      killed: before.runner,
      generation: before.generation,
      next: after.generation,
      tries: after.tries,
    }
  },
}
