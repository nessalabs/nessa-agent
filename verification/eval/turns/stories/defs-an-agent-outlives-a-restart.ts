import assert from "node:assert/strict"
import { gateway, story } from "../../src/index.ts"

const FROM_CLAUDE = `---
name: Change Reviewer
description: Reads a change and looks for faults
model: opus
tools: Read, Grep
---
Read the whole change first.
`

export default story(
  {
    rule: "DEFS-001",
    scenario: "a-version-stays-as-it-was-saved-and-outlives-a-restart",
    needs: ["world.local", "fault.kill"],
    world: { gateway: gateway.local() },
  },
  async ({ people, world }) => {
    const before = (await people.owner.app()).definitions
    const turned = await before.convert({
      from: "claude",
      to: "nessa",
      text: FROM_CLAUDE,
    })
    const fates = new Map(turned.fields.map(({ field, fate }) => [field, fate]))
    assert.equal(fates.get("name"), "changed")
    assert.equal(fates.get("tools"), "kept_aside")

    const agent = { kind: "agent", name: "change-reviewer" } as const
    const files = [{ path: "AGENT.md", text: turned.text }]
    const first = await before.save({ ...agent, files, ifLatest: 0 })
    assert.deepEqual([first.latest, first.inUse], [1, 1])

    await world.faults.kill("gateway", "SIGKILL")
    await world.faults.restart("gateway")

    const after = (await people.owner.app()).definitions
    const text = turned.text.replace("first.", "first, twice.")
    const second = await after.save({
      ...agent,
      files: [{ path: "AGENT.md", text }],
      note: "Reads twice",
      ifLatest: 1,
    })
    assert.deepEqual([second.latest, second.inUse], [2, 1], "saving is not using")
    await assert.rejects(after.save({ ...agent, files, ifLatest: 1 }), {
      code: "definition_changed",
    })
    await after.setInUse({ ...agent, version: 2, ifInUse: 1 })

    const inUse = await after.get(agent)
    assert.equal(inUse.version.note, "Reads twice")
    const path = "AGENT.md"
    const now = await after.readFile({ ...agent, version: 2, path })
    assert.equal(inUse.version.version, 2)
    assert.equal(now.text, text)
    const old = await after.readFile({ ...agent, version: 1, path })
    assert.equal(old.text, files[0].text, "the first version changed")
    const back = await after.convert({
      from: "nessa",
      to: "claude",
      text: old.text,
    })
    assert.match(back.text, /^name: "Change Reviewer"$/m)
    assert.match(back.text, /^tools: Read, Grep$/m)
  },
)
