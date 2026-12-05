import { startLocalSandboxHost } from "../lib/local-sandbox-host.mjs"

/**
 * The local-process sandbox provider and its process table
 * (`lib/local-sandbox-host.mjs`). The registry ends it through the deferred
 * close alone, which fails when a runner outlives the host.
 */
export default {
  name: "sandboxHost",
  needs: [],
  async start(context) {
    const { close, ...host } = await startLocalSandboxHost({
      environment: context.environment,
    })
    context.defer(async () => {
      const left = await close()
      if (left.length) throw new Error(`sandbox runners still running: ${left.join(", ")}`)
    })
    return host
  },
}
