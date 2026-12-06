export default {
  kind: "lostStart",
  needs: ["sandboxRunners"],
  weight: 1,
  async apply(world) {
    const sandbox = world.fixtures.sandboxRunners
    const before = await sandbox.settle(world.pair, "before a lost start")
    const reset = await sandbox.reset(world.pair)
    if (reset.sandbox?.state !== "asleep")
      throw new Error(`a reset answered ${JSON.stringify(reset.sandbox)}, not asleep`)
    sandbox.dropNextStart()
    const after = await sandbox.settle(world.pair, "after a lost start")
    if (sandbox.startWaitsToDrop())
      throw new Error("the chat answered without starting a runner after its reset")
    if (!(after.generation > before.generation + 1) || after.tries < 2)
      throw new Error(
        `a dropped start of generation ${before.generation + 1} left the chat on generation ${after.generation} after ${after.tries} sends`,
      )
    return { generation: before.generation, next: after.generation, tries: after.tries }
  },
}
