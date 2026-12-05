export default {
  kind: "egressRestart",
  needs: ["egressProxy"],
  weight: 1,
  async apply(world) {
    const egress = world.fixtures.egressProxy
    const before = egress.pid()
    await egress.restart()
    return { before, after: egress.pid() }
  },
}
