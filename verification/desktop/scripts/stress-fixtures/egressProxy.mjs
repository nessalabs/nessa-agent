import { egressExecutable, startEgress } from "../lib/egress-process.mjs"
import { freePort } from "../lib/server.mjs"

export { egressBuilt, egressExecutable } from "../lib/egress-process.mjs"

export default {
  name: "egressProxy",
  needs: ["modelProvider"],
  async start(context) {
    const port = await freePort()
    let egress = null
    context.defer(() => egress?.stop())
    egress = await startEgress({
      executable: egressExecutable(context),
      environment: context.environment,
      port,
      provider: context.fixtures.modelProvider,
    })
    return {
      url: egress.url,
      environment: { NESSA_EGRESS_LISTEN: `127.0.0.1:${port}` },
      pid: egress.pid,
      log: egress.log,
      kill: egress.stop,
      pause: egress.pause,
      resume: egress.resume,
      restart: egress.restart,
    }
  },
}
