import { startLocalSandboxHost } from "../lib/local-sandbox-host.mjs"

/**
 * The local-process sandbox provider and its process table
 * (`lib/local-sandbox-host.mjs`), closed with the run.
 */
export default {
  name: "sandboxHost",
  needs: [],
  async start(context) {
    const host = await startLocalSandboxHost({ environment: context.environment })
    context.defer(async () => {
      const left = await host.close()
      if (left.length) throw new Error(`sandbox runners still running: ${left.join(", ")}`)
    })
    return host
  },
}
