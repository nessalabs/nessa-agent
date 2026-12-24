import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openChat, readText, revise, runTurn } from "../artifacts.ts"
import { openToType } from "../live-typing.ts"
import { openSocket } from "../socket.ts"
import { editArtifact, publish, writeFile } from "../steps/artifacts.ts"

const ROUNDS = 6

export default story(
  {
    rule: "LIVEDOC-017",
    scenario: "the-three-saves-reach-an-open-window",
    needs: ["world.local", "agent.mock", "artifacts.listVersions"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served)
    const owner = await people.owner.app()
    const agent = world.agent("codex")
    const chat = await openChat(owner)
    const turn = (prompt: string, steps: readonly unknown[], answer: string) =>
      runTurn(owner, agent, chat, prompt, steps, answer, abort)
    const read = () => readText(owner, chat, "plan.md")
    await turn(
      "publish the plan",
      [writeFile("outputs/plan.md", "# Plan\n\nTwo.\n"), publish("outputs/plan.md")],
      "published",
    )
    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(plan)
    const id = plan.artifactId

    const socket = await openSocket({
      url: `${served.url.replace(/^http/, "ws")}/connection`,
      credential: readFileSync(served.appTokenFile, "utf8").trim(),
      clientId: "nessa-desktop",
      surfaceKind: "desktop",
      abort,
    })
    try {
      const window = await openToType(socket, id)
      await window.type("Typed first.")
      const patched = await turn(
        "patch the plan",
        [
          editArtifact(id, [{ old: "Two.", new: "Two, said the agent." }], {
            save: "patched",
          }),
        ],
        "patched ${patched.version}",
      )
      assert.ok(patched.includes("patched 3"), patched)
      assert.equal(await read(), "# Plan\n\nTwo, said the agent.\nTyped first.")

      await window.type(" Typed second.")
      const over = (baseVersion: number, save: string, keepErrors: boolean) =>
        publish(
          "outputs/plan.md",
          { artifactId: id, baseVersion, replace: true },
          { save, keepErrors },
        )
      const replaced = await turn(
        "replace the plan",
        [
          writeFile("outputs/plan.md", "# New plan\n"),
          over(3, "early", true),
          over(4, "again", false),
        ],
        "replaced ${early.error} ${again.version}",
      )
      assert.ok(replaced.includes("replaced revision_moved 5"), replaced)
      assert.equal(await read(), "# New plan\n")

      await revise(owner, chat, id, 5, "# New plan\n\nOne.\n")
      await waitFor(
        async () => [window.changedBy("agent"), window.changedBy("person")],
        ([agents, person]) => agents === 2 && person === 1,
        abort,
        "the open window to be told of all three saves",
      )
      assert.equal(window.ended(), false)

      const marks = Array.from({ length: ROUNDS }, (_, round) => `<${round}>`)
      const typing = (async () => {
        for (const mark of marks) await window.type(mark)
      })()
      const steps = marks.map((_, round) =>
        editArtifact(id, [
          {
            old: round === 0 ? "One." : `One, ${round - 1}.`,
            new: `One, ${round}.`,
          },
        ]),
      )
      await Promise.all([typing, turn("edit while someone types", steps, "edited")])
      await window.done()
      const text = await read()
      for (const mark of marks) assert.equal(text.split(mark).length, 2, text)
      assert.ok(text.includes(`One, ${ROUNDS - 1}.`), text)
    } finally {
      socket.close()
    }
  },
)
