import { useMemo } from "react"
import { storedPreference } from "./stored-preference"

export const reviewMarksLimit = 5_000

export function parseReviewMarks(stored: unknown): readonly string[] {
  if (typeof stored !== "string") return []
  try {
    const marks: unknown = JSON.parse(stored)
    return Array.isArray(marks) && marks.every((mark) => typeof mark === "string")
      ? marks.slice(-reviewMarksLimit)
      : []
  } catch {
    return []
  }
}

export function withReviewMark(
  marks: readonly string[],
  mark: string,
  reviewed: boolean,
  limit = reviewMarksLimit,
): readonly string[] {
  const others = marks.filter((each) => each !== mark)
  if (!reviewed) return others.length === marks.length ? marks : others
  const next = [...others, mark]
  return next.length > limit ? next.slice(next.length - limit) : next
}

const reviewMarks = storedPreference<readonly string[]>({
  key: "nessa.changes.reviewMarks",
  event: "nessa:review-marks",
  parse: parseReviewMarks,
  serialize: (marks) => JSON.stringify(marks),
})

export function useReviewMarks(): readonly [
  ReadonlySet<string>,
  (mark: string, reviewed: boolean) => void,
] {
  const [marks] = reviewMarks.usePreference()
  const held = useMemo(() => new Set(marks), [marks])
  return [
    held,
    (mark: string, reviewed: boolean) => {
      const current = reviewMarks.current()
      const next = withReviewMark(current, mark, reviewed)
      if (next !== current) reviewMarks.choose(next)
    },
  ] as const
}
