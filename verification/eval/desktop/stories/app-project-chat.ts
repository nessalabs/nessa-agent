import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, audited, FULL, installedApp } from "../apps.ts"
import { refusal, settled } from "../conversations.ts"

export default story(
  {
    rule: "PLUGIN-016",
    scenario: "app-starts-chat-in-own-project",
    needs: ["world.local", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const { app } = await installedApp(world, owner, "planner", [...FULL, "tabs"])
    const { app: other } = await installedApp(world, owner, "elsewhere", [
      ...FULL,
      "tabs",
    ])
    try {
      const installed = await owner.apps.installed()
      const project = installed.find((each) => each.appId === "planner")?.setup?.projectId
      assert.ok(project, "setup made the app's own project")
      const chat = randomUUID()
      await app.conversation.create({
        conversationId: chat,
        agent: AGENT,
        channelId: project,
      })
      await app.conversation.submit(app.conversation.prepare(chat, "in my project"))
      assert.equal(await settled(app, chat, "in my project", abort), "completed")
      assert.equal((await owner.conversation.read(chat)).conversationId, chat)
      assert.notEqual(
        await refusal(other.conversation.read(chat)),
        "allowed",
        "another app reads no chat in this project",
      )
      assert.notEqual(
        await refusal(
          other.conversation.create({
            conversationId: randomUUID(),
            agent: AGENT,
            channelId: project,
          }),
        ),
        "allowed",
        "another app starts no chat in this project",
      )
      await owner.apps.uninstall("planner", randomUUID())
      assert.ok(await audited(world, "planner", "app_project", "removed"))
      assert.ok(
        !(await owner.channels.list()).channels.some(
          (each) => each.channelId === project,
        ),
        "uninstall removed the app's project",
      )
      assert.notEqual(
        await refusal(owner.conversation.read(chat)),
        "allowed",
        "uninstall removed the chats in the app's project",
      )
    } finally {
      app.close()
      other.close()
    }
  },
)
