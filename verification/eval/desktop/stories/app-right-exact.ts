import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal } from "../conversations.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "APPRIGHT-002",
    scenario: "read-changes-nothing",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people }) => {
    const owner = await people.owner.app()
    const chat = () => ({ sessionId: randomUUID(), agent: AGENT })
    const { app: reader } = await installedApp(world, owner, "reader", ["sessions.read"])
    const { app: writer } = await installedApp(world, owner, "writer", [
      "sessions.change",
    ])
    try {
      await reader.sessions.list()
      assert.equal(await refusal(newChat(reader, chat())), "not_allowed")

      const own = chat()
      await newChat(writer, own)
      const read = await writer.sessions.get({ sessionId: own.sessionId })
      assert.equal(read.sessionId, own.sessionId, "changing includes reading")
      assert.equal(await refusal(writer.issues.list()), "not_allowed")

      const project = (await owner.plugins.list()).items.find(
        (app) => app.pluginId === "reader",
      )?.setup?.projectId
      assert.ok(project, "setup made the other plugin's project")
      assert.equal(
        await refusal(newChat(writer, { ...chat(), projectId: project })),
        "not_allowed",
        "its own chats are not everyone's",
      )
    } finally {
      reader.close()
      writer.close()
    }
  },
)
