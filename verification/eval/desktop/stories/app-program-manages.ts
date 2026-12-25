import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const APP = "tracker"

export default story(
  {
    rule: "MANAGE-004",
    scenario: "a-program-manages-what-it-made",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort: signal }) => {
    const { isRefusal, notAllowedDetails } = await import("@nessa/client")
    const owner = await people.owner.app()
    const { app: program } = await installedApp(world, owner, APP, [
      "issues.change",
      "sessions.change",
    ])
    try {
      const projectId = (await owner.plugins.list()).items.find(
        ({ pluginId }) => pluginId === APP,
      )?.setup?.projectId
      assert.ok(projectId, "setup made the plugin's project")

      const { methods } = await program.connection.get()
      assert.ok(methods.includes("issues.update"), "it may change issues")
      assert.ok(!methods.includes("records.set"), "it didn't ask for records")

      const asked = { projectId, title: "Experiment 1", startLead: { agent: AGENT } }
      const requestId = randomUUID()
      const [{ issue }, atOnce] = await Promise.all([
        program.issues.create(asked, { requestId }),
        program.issues.create(asked, { requestId }),
      ])
      const again = await program.issues.create(asked, { requestId })
      assert.equal(atOnce.issue.issueId, issue.issueId, "asked twice at once")
      assert.equal(atOnce.issue.lead?.sessionId, issue.lead?.sessionId)
      assert.equal(again.issue.issueId, issue.issueId, "asked twice, opened once")
      assert.equal(again.issue.lead?.sessionId, issue.lead?.sessionId, "with one lead")
      await assert.rejects(
        program.issues.create({ ...asked, title: "Another" }, { requestId }),
        (error) => isRefusal(error, "issues.create") && error.code === "request_reused",
      )
      assert.equal((await owner.issues.list({ projectId })).items.length, 1)

      const said = { issueId: issue.issueId, body: "Loss is flat after step 400." }
      const comment = randomUUID()
      const first = await program.issues.addComment(said, { requestId: comment })
      const second = await program.issues.addComment(said, { requestId: comment })
      assert.equal(second.entryId, first.entryId, "said twice, written once")

      const now = async () =>
        (await owner.issues.get({ issueId: issue.issueId })).issue.revision
      const { issue: renamed } = await program.issues.update({
        issueId: issue.issueId,
        ifRevision: await now(),
        title: "Experiment 1, lower rate",
      })
      assert.equal(renamed.title, "Experiment 1, lower rate")

      const sessionId = randomUUID()
      await newChat(program, { sessionId, agent: AGENT, projectId, approvalMode: "auto" })
      const events = program.sessions.follow(sessionId, { from: "first", signal })
      await world.agent(AGENT).queueTurn({ text: "The rate is lower now." })
      await sendText(program, sessionId, "Lower the rate.")
      for (;;) {
        const step = await events.next()
        assert.ok(!step.done, "the chat's events go on until its turn ends")
        if (step.value.changes.some(({ kind }) => kind === "turn.ended")) break
      }
      await program.sessions.rename({ sessionId, title: "Rate" })
      const { issue: helped } = await program.issues.setHelper({
        issueId: issue.issueId,
        ifRevision: await now(),
        sessionId,
        helping: true,
      })
      assert.deepEqual(
        helped.helpers?.map((helper) => helper.sessionId),
        [sessionId],
      )

      const closed = await program.issues.setStatus({
        issueId: issue.issueId,
        ifRevision: await now(),
        action: "close",
      })
      assert.equal(closed.issue.status, "done")
      const { entries } = await owner.issues.get({ issueId: issue.issueId })
      const theirs = entries.filter(({ author }) => JSON.stringify(author).includes(APP))
      assert.ok(theirs.length >= 4, "the timeline names the program")

      const elsewhere = await owner.projects.list()
      const other = elsewhere.items.find((project) => project.projectId !== projectId)
      assert.ok(other, "the person has a project of their own")
      const refused = await program.issues
        .create({ projectId: other.projectId, title: "Not mine" })
        .catch((error: unknown) => error)
      assert.deepEqual(notAllowedDetails(refused), {
        missing: "issues.change.everywhere",
      })
      const never = await program.sessions
        .delete({ sessionId })
        .catch((error: unknown) => error)
      assert.deepEqual(notAllowedDetails(never), { closed: true })
    } finally {
      program.close()
    }
  },
)
