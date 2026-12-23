import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal } from "../conversations.ts"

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
      (await owner.agents.list()).agents.find(({ agent }) => agent === AGENT)
        ?.defaultModel ?? "default"
    const channel = await owner.channels.create({
      requestId: randomUUID(),
      name: "The person's own",
      agent: AGENT,
      model,
      coordinator: false,
    })
    const { app: reader } = await installedApp(world, owner, "reader", ["projects.read"])
    const { app: watcher } = await installedApp(world, owner, "watcher", [
      "projects.read.everywhere",
    ])
    const { app: changer } = await installedApp(world, owner, "changer", [
      "projects.change.everywhere",
    ])
    const on = () => ({ requestId: randomUUID(), channelId: channel.channelId, on: true })
    const coordinated = async () =>
      (await owner.channels.list()).channels.find(
        ({ channelId }) => channelId === channel.channelId,
      )?.coordinatorOn
    try {
      const everything = (await owner.channels.list()).channels.map(
        ({ channelId }) => channelId,
      )
      const own = (await reader.channels.list()).channels.map(
        ({ channelId }) => channelId,
      )
      assert.equal(own.length, 1)
      assert.ok(everything.includes(own[0] ?? ""))
      assert.ok(!own.includes(channel.channelId))
      assert.deepEqual(
        (await watcher.channels.list()).channels.map(({ channelId }) => channelId).sort(),
        [...everything].sort(),
      )

      for (const app of [reader, watcher]) {
        assert.equal(await refusal(app.channels.setCoordinator(on())), "forbidden")
      }
      assert.equal(await coordinated(), false)
      await changer.channels.setCoordinator(on())
      assert.equal(await coordinated(), true)

      const made = await changer.channels.create({
        requestId: randomUUID(),
        name: "Made by a plugin",
        agent: AGENT,
        model,
      })
      assert.ok(
        (await owner.channels.list()).channels.some(
          ({ channelId }) => channelId === made.channelId,
        ),
      )
    } finally {
      reader.close()
      watcher.close()
      changer.close()
    }
  },
)
