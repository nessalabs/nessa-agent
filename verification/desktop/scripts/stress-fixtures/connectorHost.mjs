import { join } from "node:path"
import { startFakeGithub } from "../lib/fake-github.mjs"
import { startFakeSlack } from "../lib/fake-slack.mjs"

export default {
  name: "connectorHost",
  needs: [],
  async start(context) {
    const github = await startFakeGithub()
    let slack
    try {
      slack = await startFakeSlack({
        accessTtl: Number(context.knobs?.connectorTtl ?? 3600),
      })
    } catch (error) {
      await github.close()
      throw error
    }
    return {
      github,
      slack,
      githubApp: github.app(join(context.directory, "connector-github-app.json")),
      refreshes: () => slack.refreshes(),
      calls: () => slack.calls(),
      environment: {},
      async close() {
        const outcomes = await Promise.allSettled([github.close(), slack.close()])
        const failed = outcomes
          .filter((outcome) => outcome.status === "rejected")
          .map((outcome) => outcome.reason)
        if (failed.length)
          throw new AggregateError(failed, "connectorHost cleanup failed")
      },
    }
  },
}
