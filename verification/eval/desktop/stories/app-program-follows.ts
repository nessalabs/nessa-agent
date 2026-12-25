import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const APP = "tracker"

export default story(
  {
    rule: "FOLLOW-042",
    scenario: "a-program-is-told-what-an-agent-writes",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const { app: program } = await installedApp(world, owner, APP, [
      "records.change",
      "sessions.change",
    ])
    const leave = new AbortController()
    const signal = AbortSignal.any([abort, leave.signal])
    try {
      const projectId = (await owner.plugins.list()).items.find(
        ({ pluginId }) => pluginId === APP,
      )?.setup?.projectId
      assert.ok(projectId, "setup made the plugin's project")
      const records = program.records.follow({ prefix: "runs/" }, { signal })
      const told = async (key: string) => {
        for (;;) {
          const step = await records.next()
          assert.ok(!step.done, `the follow told ${key}`)
          const found = step.value.changes.find((record) => record.key === key)
          if (found) return found
        }
      }

      await program.records.set({ key: "other", json: "0" })
      await program.records.set({ key: "runs/plan", json: '"warm up"' })
      const own = await told("runs/plan")
      assert.equal(own.json, '"warm up"')
      assert.equal(own.sessionId ?? null, null, "the program wrote this one itself")

      await world.agent(AGENT).queueTurn({
        steps: [
          {
            do: "tool",
            title: "Write a record",
            call: {
              server: "nessa-records",
              tool: "write_record",
              arguments: { key: "runs/result", value: { score: 71.5 } },
            },
          },
        ],
      })
      const sessionId = randomUUID()
      await newChat(program, { sessionId, agent: AGENT, projectId, approvalMode: "auto" })
      const events = program.sessions.follow(sessionId, { from: "first", signal })
      await sendText(program, sessionId, "Run it.")
      const written = await told("runs/result")
      assert.deepEqual(JSON.parse(written.json), { score: 71.5 })
      assert.equal(written.sessionId, sessionId, "it names the chat that wrote it")

      let ended = false
      while (!ended) {
        const step = await events.next()
        assert.ok(!step.done, "the chat's events go on until its turn ends")
        ended = step.value.changes.some(({ kind }) => kind === "turn.ended")
      }

      await program.records.delete({ key: "runs/plan" })
      for (;;) {
        const step = await records.next()
        assert.ok(!step.done, "the follow starts again after a deletion")
        if (!step.value.start) continue
        assert.deepEqual(
          step.value.changes.map(({ key }) => key),
          ["runs/result"],
        )
        break
      }
    } finally {
      leave.abort()
      program.close()
    }
  },
)
