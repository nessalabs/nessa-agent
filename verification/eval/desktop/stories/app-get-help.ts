import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal } from "../conversations.ts"

export default story(
  {
    rule: "PLUGIN-003",
    scenario: "get-help-without-asking",
    needs: ["world.local", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people }) => {
    const owner = await people.owner.app()
    const { app } = await installedApp(world, owner, "student-workspace", [
      "issues.change",
      "sessions.change",
    ])
    const { app: narrow } = await installedApp(world, owner, "flashcards", [
      "issues.change",
    ])
    try {
      const installed = (await owner.plugins.list()).items
      const project = (appId: string) =>
        installed.find((each) => each.pluginId === appId)?.setup?.projectId
      const own = project("student-workspace")
      assert.ok(own, "setup made the app's own project")
      const help = (
        await app.issues.create({
          projectId: own,
          title: "Help me with chapter 3",
          startLead: { agent: AGENT },
        })
      ).issue
      const lead = help.lead?.sessionId
      assert.ok(lead, "the issue starts its agent lead")
      assert.equal(
        (await owner.sessions.get({ sessionId: lead })).sessionId,
        lead,
        "PLUGIN-016: the lead is the person's chat in the app's project",
      )
      assert.deepEqual(
        help.createdBy,
        {
          kind: "plugin",
          id: "student-workspace",
          person: owner.productSession.principalId,
        },
        "PLUGIN-010: the issue names the app and the person",
      )
      const read = await owner.issues.get({ issueId: help.issueId })
      assert.equal(read.issue.createdBy.kind, "plugin")
      const narrowProject = project("flashcards")
      assert.ok(narrowProject)
      assert.notEqual(
        await refusal(
          narrow.issues
            .create({
              projectId: narrowProject,
              title: "No lead without its chats",
              startLead: { agent: AGENT },
            })
            .then(({ issue }) => issue),
        ),
        "allowed",
        "a lead needs its chats left on",
      )
      const listed = await owner.issues.list({ projectId: narrowProject })
      assert.equal(listed.items.length, 0, "a refused lead writes nothing")
      await owner.plugins.uninstall(
        { pluginId: "student-workspace" },
        { requestId: randomUUID() },
      )
      assert.notEqual(
        await refusal(owner.sessions.get({ sessionId: lead })),
        "allowed",
        "PLUGIN-011: uninstall removes the lead with the app's project",
      )
    } finally {
      app.close()
      narrow.close()
    }
  },
)
