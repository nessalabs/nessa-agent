import { startFakeCloudHost } from "../lib/local-sandbox-host.mjs"

export default {
  name: "ec2Host",
  needs: [],
  async start(context) {
    const { close, ...host } = await startFakeCloudHost("ec2", {
      environment: context.environment,
    })
    context.defer(close)
    return host
  },
}
