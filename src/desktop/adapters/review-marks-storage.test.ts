import { describe, expect, it } from "vitest"
import { parseReviewMarks, withReviewMark } from "./review-marks-storage"

describe("reviewed marks kept on this device", () => {
  it("drops the oldest mark first past the limit", () => {
    expect(withReviewMark(["a", "b", "c"], "d", true, 3)).toEqual(["b", "c", "d"])
  })

  it("moves a mark ticked again to the newest end", () => {
    expect(withReviewMark(["a", "b", "c"], "a", true, 3)).toEqual(["b", "c", "a"])
  })

  it("removes an unticked mark and keeps the list when there was none", () => {
    const marks = ["a", "b"]
    expect(withReviewMark(marks, "a", false)).toEqual(["b"])
    expect(withReviewMark(marks, "z", false)).toBe(marks)
  })

  it("reads nothing from storage that is not a list of marks", () => {
    expect(parseReviewMarks(null)).toEqual([])
    expect(parseReviewMarks("{")).toEqual([])
    expect(parseReviewMarks("[1]")).toEqual([])
    expect(parseReviewMarks('["a"]')).toEqual(["a"])
  })
})
