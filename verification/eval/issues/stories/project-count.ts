import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner, inAnotherWindow } from "../client.ts"
import { follow } from "../feed.ts"
import { secondProject } from "../projects.ts"
import { WITH_PROJECTS, agentWorld } from "../world.ts"

export default story(
  {
    rule: "IFEED-004",
    scenario: "new-issue-is-counted-in-its-project",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    await inAnotherWindow(people, (watcher) =>
      asOwner(people, async (writer) => {
        const other = await secondProject(writer)
        await writer.calls.issues.create({ projectId: "default", title: "Default one" })
        const feed = follow(watcher, {}, abort)
        const openIn = (projectId: string) =>
          feed.counts?.projects.find((each) => each.projectId === projectId)?.open
        await feed.until(() => openIn("default") === 1, "default counted once")
        assert.equal(openIn(other), undefined, "a project with no issues is listed")
        const made = (
          await writer.calls.issues.create({ projectId: other, title: "Other one" })
        ).issue
        await feed.until(() => openIn(other) === 1, "the new project's issue counted")
        assert.equal(openIn("default"), 1)
        await writer.calls.issues.setStatus({
          issue: made.issueId,
          version: made.version,
          action: "close",
        })
        await feed.until(
          () => (openIn(other) ?? 0) === 0,
          "the closed issue no longer counted",
        )
        await feed.stop()
      }),
    )
  },
)
