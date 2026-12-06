import { startEc2SandboxHost } from "../lib/local-sandbox-host.mjs"

export default {
  name: "ec2Host",
  needs: [],
  async start(context) {
    const { close, ...host } = await startEc2SandboxHost({
      environment: context.environment,
    })
    context.defer(close)
    return host
  },
}
