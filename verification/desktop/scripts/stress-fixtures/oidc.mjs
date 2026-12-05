import { startFakeOidc } from "../lib/fake-oidc.mjs"

export default {
  name: "oidc",
  needs: [],
  async start(context) {
    const idp = await startFakeOidc({ ttl: Number(context.knobs?.oidcTtl ?? 300) })
    context.defer(() => idp.close())
    return { idp, environment: idp.environment() }
  },
}
