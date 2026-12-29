import { describe, expect, it } from "vitest"
import type { ChangeGuide } from "../../workspace/model/changes"
import { guideAt, guideOffer, shownPullGuide, type GuideWork } from "./pull-guide"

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
    expect(guideOffer({ ...at, held: none, work: "none" })?.actions).toEqual([
      { label: "Create guide", step: "write" },
    ])
    expect(guideOffer({ ...at, held: earlier, work: "none" })?.actions).toEqual([
      { label: "Update guide", step: "write" },
    ])
  })

  it("offers nothing over a guide for the changes shown, whatever the agent does", () => {
    for (const work of works)
      expect(guideOffer({ ...at, held: current, work })).toBeNull()
  })

  it("never offers a second agent while one is at work", () => {
    for (const held of [none, earlier, null])
      for (const failure of [null, "failed"])
        for (const work of ["writing", "asking"] as const)
          expect(guideOffer({ ...at, held, work, failure })?.actions).toEqual([
            { label: "Open chat", step: "openChat" },
          ])
  })

  it("leads to the chat of an agent that stopped, and says what is shown", () => {
    const missing = guideOffer({ ...at, held: none, work: "ended" })
    expect(missing?.message).toBe("The agent stopped without saving a guide.")
    expect(missing?.actions?.map(({ step }) => step)).toEqual(["write", "openChat"])
    const older = guideOffer({ ...at, held: earlier, work: "ended" })
    expect(older?.message).toBe(
      "The agent stopped. This guide was written for earlier changes.",
    )
    expect(older?.actions?.map(({ step }) => step)).toEqual(["write", "openChat"])
  })

  it("still leads to a stopped agent’s chat when another can’t be started", () => {
    const offer = guideOffer({ ...at, held: none, work: "ended", refused: true })
    expect(offer?.actions?.map(({ step }) => step)).toEqual(["write", "openChat"])
  })

  it("does not call an unread guide a missing one", () => {
    expect(
      guideOffer({ ...at, held: null, work: "none", failure: "No answer." }),
    ).toMatchObject({ title: "The guide could not be read", message: "No answer." })
  })

  it("offers no button where no agent can be asked", () => {
    expect(
      guideOffer({ ...at, held: none, work: "none", canWrite: false })?.actions,
    ).toEqual([])
  })
})

describe("guideAt", () => {
  it("never calls a guide current for changes it was not asked about", () => {
    const at = (head: string, base = "main") => ({ head, base })
    expect(guideAt({ at: at("a"), guide: current }, at("a"))?.current).toBe(true)
    expect(guideAt({ at: at("a"), guide: current }, at("b"))?.current).toBe(false)
    expect(guideAt({ at: at("a"), guide: current }, at("a", "next"))?.current).toBe(false)
    expect(guideAt({ at: at("a"), guide: earlier }, at("a"))?.current).toBe(false)
    expect(guideAt({ at: at("a"), guide: null }, at("a"))).toBeNull()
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
