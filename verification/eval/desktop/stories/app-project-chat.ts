import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, audited, FULL, installedApp } from "../apps.ts"
import { refusal, settled } from "../conversations.ts"
import { everyProject, newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PLUGIN-016",
    scenario: "app-starts-chat-in-own-project",
    needs: ["world.local", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const { app } = await installedApp(world, owner, "planner", FULL)
    const { app: other } = await installedApp(world, owner, "elsewhere", FULL)
    try {
      const installed = (await owner.plugins.list()).items
      const project = installed.find((each) => each.pluginId === "planner")?.setup
        ?.projectId
      assert.ok(project, "setup made the app's own project")
      const chat = randomUUID()
      await newChat(app, {
        sessionId: chat,
        agent: AGENT,
        projectId: project,
      })
      await sendText(app, chat, "in my project")
      assert.equal(await settled(app, chat, "in my project", abort), "completed")
      assert.equal((await owner.sessions.get({ sessionId: chat })).sessionId, chat)
      assert.notEqual(
        await refusal(other.sessions.get({ sessionId: chat })),
        "allowed",
        "another app reads no chat in this project",
      )
      assert.notEqual(
        await refusal(
          newChat(other, {
            sessionId: randomUUID(),
            agent: AGENT,
            projectId: project,
          }),
        ),
        "allowed",
        "another app starts no chat in this project",
      )
      await owner.plugins.uninstall({ pluginId: "planner" }, { requestId: randomUUID() })
      assert.ok(await audited(world, "planner", "app_project", "removed"))
      assert.ok(
        !(await everyProject(owner)).channels.some((each) => each.projectId === project),
        "uninstall removed the app's project",
      )
      assert.notEqual(
        await refusal(owner.sessions.get({ sessionId: chat })),
        "allowed",
        "uninstall removed the chats in the app's project",
      )
    } finally {
      app.close()
      other.close()
    }
  },
)
