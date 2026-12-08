import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner, endpoint } from "../client.ts"
import { follow } from "../feed.ts"
import { secondProject } from "../projects.ts"
import { WITH_PROJECTS, gatewayWorld } from "../world.ts"

export default story(
  {
    rule: "IFEED-004",
    scenario: "new-issue-is-counted-in-its-project",
    needs: WITH_PROJECTS,
    world: gatewayWorld(),
  },
  async ({ world, abort }) => {
    await asOwner(endpoint(world), (watcher) =>
      asOwner(endpoint(world), async (writer) => {
        const other = await secondProject(writer)
        await writer.issues.create({ projectId: "default", title: "Default one" })
        const feed = await follow(watcher, null)
        const openIn = (projectId: string) =>
          feed.counts.at(-1)?.projects.find((each) => each.projectId === projectId)?.open
        await feed.until(() => openIn("default") === 1, abort, "default counted once")
        assert.equal(openIn(other), undefined, "a project with no issues is listed")
        const made = await writer.issues.create({ projectId: other, title: "Other one" })
        await feed.until(
          () => openIn(other) === 1,
          abort,
          "the new project's issue counted",
        )
        assert.equal(openIn("default"), 1)
        await writer.issues.setStatus({
          issue: made.issueId,
          version: made.version,
          action: "close",
        })
        await feed.until(
          () => (openIn(other) ?? 0) === 0,
          abort,
          "the closed issue no longer counted",
        )
        await feed.subscription.close()
      }),
    )
  },
)
