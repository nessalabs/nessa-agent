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
    const chat = () => ({ conversationId: randomUUID(), agent: AGENT })
    const { app: reader } = await installedApp(world, owner, "reader", ["chats.read"])
    const { app: writer } = await installedApp(world, owner, "writer", ["chats.change"])
    try {
      await reader.calls.sessions.list()
      assert.equal(await refusal(newChat(reader, chat())), "forbidden")

      const own = chat()
      await newChat(writer, own)
      const read = await writer.calls.sessions.get({ conversationId: own.conversationId })
      assert.equal(read.conversationId, own.conversationId, "changing includes reading")
      assert.equal(await refusal(writer.calls.issues.list()), "forbidden")

      const project = (await owner.calls.plugins.list()).apps.find(
        (app) => app.appId === "reader",
      )?.setup?.projectId
      assert.ok(project, "setup made the other plugin's project")
      assert.equal(
        await refusal(newChat(writer, { ...chat(), channelId: project })),
        "forbidden",
        "its own chats are not everyone's",
      )
    } finally {
      reader.close()
      writer.close()
    }
  },
)
