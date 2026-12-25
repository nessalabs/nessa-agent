import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { openSocket } from "../socket.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "LIVEDOC-011",
    scenario: "a-published-file-opens-live-until-it-is-deleted",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served)
    const owner = await people.owner.app()
    const chat = await openChat(owner)
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      "publish the plan",
      [writeFile("outputs/plan.md", "# Plan\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const [artifact] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(artifact)

    const socket = await openSocket({
      url: `${served.url.replace(/^http/, "ws")}/connection`,
      credential: readFileSync(served.appTokenFile, "utf8").trim(),
      clientId: "nessa-desktop",
      surfaceKind: "desktop",
      abort,
    })
    try {
      const ask = { artifactId: artifact.artifactId }
      const joined = await socket.request("docs.join", ask)
      assert.equal(joined.canWrite, true)

      await owner.sessions.delete({ sessionId: chat, deleteArtifacts: true })
      const [ended] = await waitFor(
        async () => socket.events.filter(({ event }) => event === "docs.followEnded"),
        (seen) => seen.length > 0,
        abort,
        "the open document to end",
      )
      assert.deepEqual(ended?.payload, { liveId: joined.liveId, reason: "removed" })
      await assert.rejects(socket.request("docs.join", ask), /not_found/)
    } finally {
      socket.close()
    }
  },
)
