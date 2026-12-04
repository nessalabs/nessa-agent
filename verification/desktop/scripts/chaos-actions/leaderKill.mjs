export default {
  kind: "leaderKill",
  needs: [],
  weight: 1,
  async apply(world) {
    const leader = await world.pair.leader()
    const epoch = leader.epoch()
    leader.kill()
    await leader.exited(5_000)
    const next = await world.pair.leader(30_000 + world.pair.ttlMs * 4)
    await world.pair.start(leader.slot)
    return { killed: leader.slot, epoch, next: next.slot, nextEpoch: next.epoch() }
  },
}
