import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { newChat } from "../../src/client-steps.ts"
import { artifactsNamed, readText, runTurn } from "../artifacts.ts"
import { decisionFor, executionOf, nudgeTurns } from "../nudge.ts"
import { auditRecords } from "../records/audit.ts"
import { editArtifact, publish, writeFile } from "../steps/artifacts.ts"

const outline = "# Lisbon\n\n## Where we stay\n\n## What it costs\n"
const stay = "## Where we stay\n\nA flat in Alfama."
const costs = "## What it costs\n\nAbout 900."

export default story(
  {
    rule: "NUDGE-002",
    scenario: "edited-since-not-asked",
    needs: ["world.local", "agent.mock", "records.read"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      records: [auditRecords],
    },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const codex = world.agent("codex")
    const { sessionId: chat } = await newChat(owner, { agent: "codex" })
    const id = "${made.artifactId}"
    await runTurn(
      owner,
      codex,
      chat,
      "plan our trip",
      [
        writeFile("lisbon.md", outline),
        publish("lisbon.md", undefined, { save: "made" }),
        editArtifact(id, [{ old: "## Where we stay", new: stay }]),
      ],
      "The costs come next.",
      abort,
    )
    const again = "add the costs"
    const [made] = await artifactsNamed(owner, chat, "lisbon.md")
    assert.ok(made, "the document is in the chat")
    await runTurn(
      owner,
      codex,
      chat,
      again,
      [editArtifact(made.artifactId, [{ old: "## What it costs", new: costs }])],
      "The costs are in `lisbon.md`.",
      abort,
    )
    const decided = await decisionFor(
      world.records,
      chat,
      await executionOf(owner, chat, again),
      abort,
    )
    assert.equal(decided.decision, "already_shown")
    assert.deepEqual(decided.names, ["lisbon.md"])
    assert.deepEqual(await nudgeTurns(owner, chat), [])
    assert.equal(
      await readText(owner, chat, "lisbon.md"),
      outline.replace("## Where we stay", stay).replace("## What it costs", costs),
    )
  },
)
