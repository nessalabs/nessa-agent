import assert from "node:assert/strict"
import { readFileSync, statSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { signInToPages, VAULT_PASSWORD } from "../pages/share-box.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { end, publish, publishPage, say, writeFile } from "../steps/artifacts.ts"
import { askToPublish } from "../steps/pages.ts"

const PAGE = "<!doctype html><title>Surprise party</title><p>Hide at six</p>\n"
const PRIVATE = [
  "Surprise party",
  "Hide at",
  "party.html",
  "put it online",
  "http",
  VAULT_PASSWORD,
]

type Line = {
  readonly run: string
  readonly by: string
  readonly event: string
  readonly part?: string
  readonly step?: string
  readonly details?: { readonly conversation?: string }
  readonly before?: readonly (readonly [number, string])[]
}

export default story(
  {
    rule: "DEVRUN-001",
    scenario: "a-lost-answer-is-found-by-its-id",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const cloud = await startPagesCloud(() => world.clock.wallNow())
    try {
      await world.server.restart({
        env: { NESSA_CLOUD_APP: cloud.writeConfig(world.server.directory) },
      })
      const owner = await people.owner.client()
      await signInToPages(owner, abort)
      const client = await people.owner.app()
      const agent = world.agent("codex")
      const { page } = await people.owner.window("chromium")
      const chat = await createChatInWindow(
        page,
        client,
        agent,
        "open chat for a party page",
        "ready to publish",
        abort,
      )
      await agent.queueTurn({
        steps: [
          writeFile("party.html", PAGE),
          publish("party.html", undefined, { save: "kept" }),
          publishPage(
            "${kept.artifactId}",
            { access: "public", name: "party" },
            { save: "page", keepErrors: true },
          ),
          say("Tried"),
          end,
        ],
      })
      cloud.loseNextSwitchAnswer()
      await askToPublish({
        cloud,
        client,
        page,
        chat,
        text: "put it online",
        answer: "allow",
        abort,
      })

      const [lost] = cloud.runsThatLostAnAnswer
      assert.match(String(lost), /^[0-9A-HJKMNP-TV-Z]{12}$/)
      const path = join(world.server.namespace, "logs", "runs.log")
      const lines = await waitFor(
        () =>
          readFileSync(path, "utf8")
            .trimEnd()
            .split("\n")
            .map((line) => JSON.parse(line) as Line)
            .filter(({ run }) => run === lost),
        (found) => found.some(({ event }) => event === "page.changed"),
        abort,
        "the page's change to be in the records",
      )
      assert.deepEqual(
        lines.map(({ event }) => event),
        [
          "page.person_asked",
          "page.person_answered",
          "page.change_requested",
          "failed",
          "page.changed",
        ],
      )
      const failed = lines.find(({ event }) => event === "failed")
      assert.equal(failed?.part, "nessa-cloud")
      assert.equal(failed?.step, "POST /pages/*/switch")
      const before = failed?.before?.map(([, step]) => step) ?? []
      assert.ok(before.includes("nessa-cloud POST /pages"), before.join())

      await client.calls.sessions.delete({ conversationId: chat })
      const told = await waitFor(
        () =>
          readFileSync(path, "utf8")
            .trimEnd()
            .split("\n")
            .map((line) => JSON.parse(line) as Line)
            .filter(({ details }) => details?.conversation === chat),
        (found) => found.some(({ event }) => event === "conversation.deleted"),
        abort,
        "the end of the chat to be in the records",
      )
      const events = told.map(({ event }) => event)
      assert.ok(events.includes("conversation.agent_started"), events.join())
      const by = (event: string) =>
        told.filter((line) => line.event === event).map((line) => line.by)
      assert.deepEqual(by("conversation.created"), ["conversation.create"])
      assert.deepEqual(by("conversation.deleted"), ["conversation.delete"])
      assert.deepEqual(by("turn.admitted"), ["turn", "turn"])
      assert.deepEqual(by("turn.requested"), ["conversation.send", "conversation.send"])
      const asked = told.filter(({ event }) => event === "turn.admitted")
      const done = told.filter(({ event }) => event === "turn.finished")
      assert.deepEqual(
        done.map(({ run }) => run),
        asked.map(({ run }) => run),
      )

      await owner.calls.agents.setNativeHooks(
        { agent: "codex", enabled: false },
        { requestId: "own-hooks-off" },
      )
      const hooks = await waitFor(
        () =>
          readFileSync(path, "utf8")
            .trimEnd()
            .split("\n")
            .map((line) => JSON.parse(line) as Line)
            .filter(({ by }) => by === "agents.setNativeHooks"),
        (found) => found.length === 2,
        abort,
        "the change of the agent's own hooks to be in the records",
      )
      assert.deepEqual(
        hooks.map(({ event }) => event),
        ["agent.own_hooks_change_requested", "agent.own_hooks_set"],
      )
      assert.equal(new Set(hooks.map(({ run }) => run)).size, 1)

      const kept = readFileSync(path, "utf8")
      const all = kept
        .trimEnd()
        .split("\n")
        .map((line) => JSON.parse(line) as Line)
      const signIn = all.filter(({ event }) => event.startsWith("cloud."))
      assert.deepEqual(signIn.map(({ event }) => event).slice(0, 2), [
        "cloud.connect_requested",
        "cloud.connected",
      ])
      assert.equal(new Set(signIn.slice(0, 2).map(({ run }) => run)).size, 1)
      const vault = all.filter(({ by }) => by === "vault.setup")
      assert.deepEqual(
        vault.map(({ event }) => event),
        ["vault.setup_requested", "vault.set_up"],
      )
      assert.equal(new Set(vault.map(({ run }) => run)).size, 1)
      for (const secret of PRIVATE) assert.ok(!kept.includes(secret), secret)
      assert.equal(statSync(path).mode & 0o777, 0o600)
    } finally {
      await cloud.close()
    }
  },
)
