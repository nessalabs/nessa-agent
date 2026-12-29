import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, connectApp, installedApp } from "../apps.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { loadClient } from "../../src/person.ts"

const APP = "tracker"

export default story(
  {
    rule: "MANAGE-004",
    scenario: "a-program-manages-what-it-made",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort: signal }) => {
    const { isRefusal, notAllowedDetails } = await loadClient()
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
      await sendText(program, sessionId, "Lower the rate.")
      for (;;) {
        const step = await events.next()
        assert.ok(!step.done, "the chat's events go on until its turn ends")
        if (step.value.changes.some(({ kind }) => kind === "turn.ended")) break
      }
      await program.sessions.rename({ sessionId, title: "Rate" })
      const named = await program.sessions.get({ sessionId })
      assert.ok(JSON.stringify(named).includes("Rate"), "it reads the new title")
      const read = await program.sessions.getTranscript({ sessionId })
      assert.ok(JSON.stringify(read).includes("Lower the rate."), "and what was said")
      await program.sessions.archive({ sessionId })
      await program.sessions.unarchive({ sessionId })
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

      const { project: other } = await owner.projects.create(
        {
          name: "Their own",
          agent: AGENT,
          model: (await owner.agents.list()).items.find(({ agent }) => agent === AGENT)
            ?.defaultModel as string,
          coordinator: false,
        },
        { requestId: randomUUID() },
      )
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

      await owner.plugins.setPermission(
        { pluginId: APP, permission: "sessions.change", on: false },
        { requestId: randomUUID() },
      )
      const issued = await owner.plugins.issueCredential(
        { pluginId: APP },
        { requestId: randomUUID() },
      )
      const next = await connectApp(world, issued.credential)
      try {
        const { methods: left } = await next.connection.get()
        assert.ok(!left.includes("sessions.rename"), "it is told what is left")
        assert.ok(left.includes("issues.update"))
        const later = await next.issues.addComment(said, { requestId: comment })
        assert.equal(later.entryId, first.entryId, "a new key finds it too")
      } finally {
        next.close()
      }
    } finally {
      program.close()
    }
  },
)
