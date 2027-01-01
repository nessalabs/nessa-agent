import type { DefinitionFound, DefinitionFoundReady } from "./found"
import { expect, it } from "vitest"
import { missingSkills, onComputer, skillsFirst, withItsSkills } from "./found"

const item = (
  kind: DefinitionFound["kind"],
  name: string,
  more: Partial<DefinitionFoundReady> = {},
  source = "claude",
): DefinitionFound => ({
  id: `${source}/${kind}/${name}`,
  kind,
  source,
  ready: {
    name,
    description: "Use it.",
    standing: "new",
    latest: 0,
    archived: false,
    fields: [],
    needs: [],
    leftOut: 0,
    ...more,
  },
})

it("spec_defspage_007_only_what_can_be_added_is_offered_once", () => {
  const { addable, unusable } = onComputer(
    [
      item("skill", "one"),
      item("skill", "one", {}, "shared"),
      item("agent", "one"),
      item("skill", "kept", { standing: "same" }),
      item("skill", "away", { archived: true, standing: "changed" }),
      item("skill", "newer", { standing: "changed", latest: 2 }),
      {
        id: "claude/agent/broken.md",
        kind: "agent",
        source: "claude",
        problem: { file: "broken.md", problem: "unreadable" },
      },
    ],
    [],
  )
  expect(addable.map(({ id }) => id)).toEqual([
    "claude/skill/one",
    "claude/agent/one",
    "claude/skill/newer",
  ])
  expect(unusable.map(({ id }) => id)).toEqual(["claude/agent/broken.md"])
})

it("spec_defspage_007_an_agent_brings_the_skills_it_needs_and_they_go_first", () => {
  const { addable } = onComputer(
    [
      item("agent", "critic", { needs: [{ name: "contrast" }] }),
      item("agent", "lost", { needs: [{ name: "gone" }] }),
      item("skill", "contrast"),
    ],
    [],
  )
  const [critic, lost] = addable
  expect(skillsFirst(addable)[0].name).toBe("contrast")
  expect(missingSkills(critic, addable)).toEqual([])
  expect(missingSkills(lost, addable)).toEqual([{ name: "gone" }])
  expect(withItsSkills(critic, addable).map(({ name }) => name)).toEqual([
    "contrast",
    "critic",
  ])
})
