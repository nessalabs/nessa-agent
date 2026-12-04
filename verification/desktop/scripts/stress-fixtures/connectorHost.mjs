import { join } from "node:path"
import { startFakeGithub } from "../lib/fake-github.mjs"
import { startFakeSlack } from "../lib/fake-slack.mjs"

export default {
  name: "connectorHost",
  needs: [],
  async start(context) {
    const github = await startFakeGithub()
    context.defer(() => github.close())
    const slack = await startFakeSlack({
      accessTtl: Number(context.knobs?.connectorTtl ?? 3600),
    })
    context.defer(() => slack.close())
    return {
      github,
      slack,
      githubApp: github.app(join(context.directory, "connector-github-app.json")),
      refreshes: () => slack.refreshes(),
      calls: () => slack.calls(),
      environment: {},
    }
  },
}
