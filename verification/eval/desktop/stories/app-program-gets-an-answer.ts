import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { newChat } from "../../src/client-steps.ts"
import { loadClient } from "../../src/person.ts"

const APP = "asker"
const RECONNECT = { maxAttempts: 60 }
const LONG = "One of many lines of a long answer.\n".repeat(4_000).trimEnd()

const says = (...chunks: string[]) => ({ do: "text", chunks })
const end = { do: "end" }

export default story(
  {
    rule: "ANSWER-006",
    scenario: "a-program-gets-an-answer",
    needs: ["world.local", "agent.mock", "fault.kill"],
    world: appWorld(),
  },
  async ({ world, people, abort: signal }) => {
    const { isRefusal, permissionTargets } = await loadClient()
    const owner = await people.owner.app()
    const agent = world.agent(AGENT)
    const { app: program } = await installedApp(
      world,
      owner,
      APP,
      ["sessions.change", "sessions.read"],
      RECONNECT,
    )
    const sessionId = randomUUID()
    const personsChat = randomUUID()
    const send = async (text: string, turnId = randomUUID()) => {
      await program.sessions.send({
        sessionId,
        turnId,
        text,
        attachments: [],
        files: [],
      })
      return { sessionId, turnId }
    }
    try {
      const projectId = (await owner.plugins.list()).items.find(
        ({ pluginId }) => pluginId === APP,
      )?.setup?.projectId
      assert.ok(projectId, "setup made the plugin's project")
      await newChat(owner, { sessionId: personsChat, agent: AGENT })

      const listed: string[] = []
      const chats = program.sessions.followList({}, { signal })
      const listing = (async () => {
        for await (const { changes } of chats) listed.push(JSON.stringify(changes))
      })()
      listing.catch(() => undefined)
      await newChat(program, { sessionId, agent: AGENT, projectId, approvalMode: "ask" })

      await agent.queueTurn({ steps: [says(LONG), end] })
      const first = await send("Tell me everything.")
      const long = await program.sessions.answer(first, { signal })
      assert.equal(long.outcome, "completed")
      assert.equal(long.turnId, first.turnId)
      assert.equal(long.text, LONG, "the whole answer, longer than one frame")
      assert.deepEqual(await program.sessions.answer(first, { signal }), long)

      await agent.queueTurn({
        steps: [
          says("I'll look first."),
          {
            do: "permission",
            title: "Edit the notes",
            kind: "edit",
            rawInput: { file_path: "notes.txt", old_string: "two", new_string: "three" },
            allow: [says("There are three.")],
          },
          end,
        ],
      })
      const second = await send("How many files are there? Correct the notes.")
      const states: string[] = []
      const counted = program.sessions.answer(second, {
        signal,
        onState: (state) => states.push(state),
      })
      const { permissions } = await waitFor(
        () => owner.sessions.get({ sessionId }),
        (view) => view.permissions.length > 0 && states.includes("waiting_for_person"),
        signal,
        "the program to hear that the agent waits for a person",
      )
      const queued = await send("Never mind.")
      await program.sessions.removeTurn({ ...queued })
      const { reviewId } = permissions[0]
      const review = await owner.chat.readReview({ sessionId, reviewId })
      const { turnId, permissionId, options } = review
      const [target] = permissionTargets({
        sessionId,
        permissions: [{ reviewId, turnId, permissionId, options }],
      })
      const allow = options.find(({ effect }) => effect === "allow")
      assert.ok(target && allow, "the person may allow it")
      await owner.chat.answerReview(target, allow.id)
      const { outcome, text } = await counted
      assert.deepEqual(
        { outcome, text },
        { outcome: "completed", text: "There are three." },
      )
      const taken = await program.sessions
        .answer(queued, { signal })
        .catch((error: unknown) => error)
      assert.ok(
        isRefusal(taken, "turns.followView")
          ? taken.code === "turn_not_found"
          : (taken as { outcome?: string }).outcome === "cancelled",
        `a message taken back never runs: ${JSON.stringify(taken)}`,
      )

      const { runtime } = await program.sessions.get({ sessionId })
      assert.ok(runtime?.model, "the chat says what it runs on")
      const { items: agents } = await owner.agents.list()
      const models = agents.find((each) => each.agent === AGENT)?.models ?? []
      const other = models.find(({ modelId }) => modelId !== runtime.model)
      assert.ok(other, "its agent has another model")
      await program.sessions.setModel(
        { sessionId, model: other.modelId },
        { requestId: randomUUID() },
      )

      const changed = await program.sessions.get({ sessionId })
      assert.equal(changed.runtime?.model, other.modelId, "it runs on the new model")

      for (const refused of [
        program.sessions.answer({ sessionId: personsChat, turnId: "any" }, { signal }),
        program.sessions.setModel({ sessionId: personsChat, model: runtime.model }),
      ]) {
        const code = await refused.then(
          () => "answered",
          (error: { code?: string }) => error.code,
        )
        assert.equal(code, "session_not_found")
      }
      await waitFor(
        async () => listed.join(""),
        (told) => told.includes(sessionId),
        signal,
        "the followed list to show the program's chat",
      )
      await chats.return()
      await listing
      assert.ok(!listed.join("").includes(personsChat), "and never the person's own")

      await agent.queueTurn({ steps: [{ do: "wait-cancel" }] })
      const cut = await send("Work through a restart.")
      await waitFor(
        () => owner.sessions.getActiveTurn({ sessionId }),
        (active) => JSON.stringify(active).includes(cut.turnId),
        signal,
        "the message to run",
      )
      await agent.queueTurn({ steps: [says("Done after all."), end] })
      const waits = program.sessions.answer(cut, { signal })
      await world.faults.kill("gateway", "SIGKILL")
      await world.faults.restart("gateway")
      const after = await waits
      assert.equal(after.outcome, "completed")
      assert.equal(after.text, "Done after all.")
    } finally {
      program.close()
    }
  },
)
