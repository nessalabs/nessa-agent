import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal } from "../conversations.ts"
import { everyProject, sameAsk } from "../../src/client-steps.ts"

export default story(
  {
    rule: "APPRIGHT-012",
    scenario: "own-is-not-everywhere",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people }) => {
    const owner = await people.owner.app()
    const model =
      (await owner.agents.list()).items.find(({ agent }) => agent === AGENT)
        ?.defaultModel ?? "default"
    const channel = (
      await owner.projects.create(
        { name: "The person's own", agent: AGENT, model, coordinator: false },
        { requestId: randomUUID() },
      )
    ).project
    const { app: reader } = await installedApp(world, owner, "reader", ["projects.read"])
    const { app: watcher } = await installedApp(world, owner, "watcher", [
      "projects.read.everywhere",
    ])
    const { app: changer } = await installedApp(world, owner, "changer", [
      "projects.change.everywhere",
    ])
    const on = () => ({ requestId: randomUUID(), projectId: channel.projectId, on: true })
    const coordinated = async () =>
      (await everyProject(owner)).channels.find(
        ({ projectId: channelId }) => channelId === channel.projectId,
      )?.coordinatorOn
    try {
      const everything = (await everyProject(owner)).channels.map(
        ({ projectId: channelId }) => channelId,
      )
      const own = (await everyProject(reader)).channels.map(
        ({ projectId: channelId }) => channelId,
      )
      assert.equal(own.length, 1)
      assert.ok(everything.includes(own[0] ?? ""))
      assert.ok(!own.includes(channel.projectId))
      assert.deepEqual(
        (await everyProject(watcher)).channels
          .map(({ projectId: channelId }) => channelId)
          .sort(),
        [...everything].sort(),
      )

      for (const app of [reader, watcher]) {
        assert.equal(
          await refusal(
            app.projects
              .setCoordinator(...sameAsk(on()))
              .then(({ project: channel }) => channel),
          ),
          "not_allowed",
        )
      }
      assert.equal(await coordinated(), false)
      await changer.projects.setCoordinator(...sameAsk(on()))
      assert.equal(await coordinated(), true)

      const made = (
        await changer.projects.create(
          { name: "Made by a plugin", agent: AGENT, model },
          { requestId: randomUUID() },
        )
      ).project
      assert.ok(
        (await everyProject(owner)).channels.some(
          ({ projectId: channelId }) => channelId === made.projectId,
        ),
      )
    } finally {
      reader.close()
      watcher.close()
      changer.close()
    }
  },
)
