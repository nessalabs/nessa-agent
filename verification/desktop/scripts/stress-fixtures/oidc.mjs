import { existsSync } from "node:fs"
import { CannotRun } from "../lib/cli.mjs"

const FAKE = new URL("../lib/fake-oidc.mjs", import.meta.url)

export default {
  name: "oidc",
  needs: [],
  async start(context) {
    if (!existsSync(FAKE))
      throw new CannotRun("oidc: lib/fake-oidc.mjs is not on this branch yet (P2-4)")
    const { startFakeOidc } = await import(FAKE)
    const idp = await startFakeOidc({ ttl: Number(context.knobs?.oidcTtl ?? 300) })
    context.defer(() => idp.close())
    return { idp, environment: idp.environment() }
  },
}
