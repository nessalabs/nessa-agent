import { startFakeCloudHost } from "../lib/local-sandbox-host.mjs"

export default {
  name: "boatHost",
  needs: [],
  async start(context) {
    const { close, ...host } = await startFakeCloudHost("boat", {
      environment: context.environment,
    })
    context.defer(close)
    return host
  },
}
