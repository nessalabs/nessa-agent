import { startLocalSandboxHost } from "../lib/local-sandbox-host.mjs"

export default {
  name: "sandboxHost",
  needs: [],
  async start(context) {
    const { close, ...host } = await startLocalSandboxHost({
      environment: context.environment,
    })
    context.defer(async () => {
      const left = await close()
      if (left.length)
        throw new Error(`sandbox runners still running: ${left.join(", ")}`)
    })
    return host
  },
}
