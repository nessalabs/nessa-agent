import { describe, expect, it } from "vitest"
import type { ChangeGuide } from "../../workspace/model/changes"
import { guideOffer, shownPullGuide, type GuideWork } from "./pull-guide"

const guide: ChangeGuide = {
  overview: { title: "t", summary: "s", points: [], flow: { unchanged: "same" } },
  parts: [{ title: "p", body: "b", files: [{ path: "a", lines: { start: 1, end: 9 } }] }],
}
const none = { guide: null, current: false }
const earlier = { guide, current: false }
const current = { guide, current: true }
const works: readonly GuideWork[] = ["none", "writing", "asking", "ended"]
const at = { failure: null, refused: false, canWrite: true }

describe("guideOffer", () => {
  it("offers to create a missing guide and to update an earlier one", () => {
    expect(guideOffer({ ...at, held: none, work: "none" })?.action).toEqual({
      label: "Create guide",
      step: "write",
    })
    expect(guideOffer({ ...at, held: earlier, work: "none" })?.action).toEqual({
      label: "Update guide",
      step: "write",
    })
  })

  it("offers nothing over a guide for the changes shown, whatever the agent does", () => {
    for (const work of works)
      expect(guideOffer({ ...at, held: current, work })).toBeNull()
  })

  it("never offers a second agent while one is at work", () => {
    for (const held of [none, earlier, null])
      for (const failure of [null, "failed"])
        for (const work of ["writing", "asking"] as const)
          expect(guideOffer({ ...at, held, work, failure })?.action?.step).not.toBe(
            "write",
          )
  })

  it("leads to the chat when the agent waits for the person", () => {
    expect(guideOffer({ ...at, held: none, work: "asking" })?.action?.step).toBe(
      "openChat",
    )
  })

  it("offers no button where no agent can be asked", () => {
    expect(
      guideOffer({ ...at, held: none, work: "none", canWrite: false })?.action,
    ).toBeUndefined()
  })
})

describe("shownPullGuide", () => {
  it("drops an earlier guide’s lines and keeps those of a current one", () => {
    const file = {
      path: "a",
      oldPath: null,
      status: "modified" as const,
      additions: 1,
      deletions: 0,
      binary: false,
      oldBlob: null,
      newBlob: "m",
      largeStamp: null,
    }
    expect(shownPullGuide(current, [file])).toEqual({ guide, stale: false })
    const shown = shownPullGuide(earlier, [file])
    expect(shown.stale).toBe(true)
    expect(shown.guide?.parts[0]?.files).toEqual([{ path: "a" }])
  })
})
