import type { Refusal } from "./latest"
import {
  moreAtOnce,
  type RuleState,
  type Standing,
  type SteerKind,
  type SteerPlace,
  type TestsStand,
  type TimeSpent,
  type ToolGroup,
  type ToolGroupKind,
  type ToolRunEnd,
  type ToolSectionId,
  type ToolShow,
} from "./scorecard"

const whole = new Intl.NumberFormat("en")

export const count = (value: number): string => whole.format(value)

export function span(ms: number): string {
  const seconds = Math.max(0, Math.round(ms / 1000))
  if (seconds < 60) return `${seconds}s`
  const minutes = Math.floor(seconds / 60)
  if (minutes >= 60) {
    const rest = minutes % 60
    return `${Math.floor(minutes / 60)}h${rest ? ` ${rest}m` : ""}`
  }
  return `${minutes}m${seconds % 60 ? ` ${seconds % 60}s` : ""}`
}

export interface StandingWords {
  readonly short: string
  readonly title: string
  readonly line: string | null
  readonly act: string | null
}

export function standingWords(standing: Standing): StandingWords {
  switch (standing.state) {
    case "working":
      return { short: "Working", title: "The agent is working", line: null, act: null }
    case "stopped":
      return {
        short: "Stopped",
        title: "Stopped before it was done",
        line: null,
        act: "Back to chat",
      }
    case "ready": {
      const parts = [
        standing.isPushed === false ? "Not pushed yet." : null,
        standing.stillFailing ? `${standing.stillFailing} still fails.` : null,
      ].filter((part) => part !== null)
      return {
        short: "Ready to review",
        title: "Ready for you to review",
        line: parts.length > 0 ? parts.join(" ") : null,
        act: null,
      }
    }
    case "needs_ok":
      return {
        short: "Needs your OK",
        title: "Waiting for your OK",
        line: `To run ${standing.tool}.`,
        act: "Answer in chat",
      }
    case "needs_answer":
      return {
        short: "Needs your answer",
        title: "Waiting for your answer",
        line: standing.question,
        act: "Answer in chat",
      }
    case "stuck":
      return {
        short: "Stuck",
        title: `The same test failed ${count(standing.failedTimes)} times`,
        line: "The agent is still trying.",
        act: "Steer it",
      }
  }
}

export const isOnYou = ({ state }: Standing): boolean =>
  state === "needs_ok" || state === "needs_answer" || state === "stuck"

export const testsWords = (tests: TestsStand): string =>
  tests.state === "not_run"
    ? "Not run yet"
    : `${tests.command} ${tests.state === "passed" ? "passed" : "failing"}`

export const timeWords = ({ totalMs, waitedOnYouMs }: TimeSpent): string =>
  waitedOnYouMs > 0 ? `${span(totalMs)}, ${span(waitedOnYouMs)} on you` : span(totalMs)

export const waitWords = ({ waitedOnYouMs, longestWait }: TimeSpent): string =>
  `Waited for you ${span(waitedOnYouMs)}${
    longestWait ? `. Longest: ${span(longestWait.ms)} for ${longestWait.on}` : ""
  }`

export const correctedWords = (corrected: number): string =>
  corrected > 0 ? `${count(corrected)} corrected` : "None broken"

export const sectionNames: Readonly<Record<ToolSectionId, string>> = {
  failing: "Still failing",
  failed: "Failed at least once",
  command: "Commands",
  edit: "Edits",
  look: "Reads and searches",
  other: "Other tools",
}

export const showNames: Readonly<Record<ToolShow, string>> = {
  everything: "Everything",
  look: "Reads and searches",
  edit: "Edits",
  command: "Commands",
  failed: "Failed",
}

const runNames: Readonly<Record<ToolGroupKind, string>> = {
  command: "runs",
  edit: "edits",
  read: "times",
  search: "times",
  other: "times",
}

export const runsWords = ({ kind, runs }: ToolGroup): string =>
  `${count(runs)} ${runNames[kind]}`

const notRun = { you: "You said no", stop: "Stopped" } as const

export function endWords(end: ToolRunEnd, isPassedLater: boolean): string {
  switch (end.state) {
    case "waiting":
      return "Waiting"
    case "running":
      return "Running"
    case "completed":
      return end.ms === null ? "Done" : span(end.ms)
    case "failed":
      return isPassedLater
        ? "Passed later"
        : end.why === "timed_out"
          ? "Timed out"
          : end.why === "refused_by_rule"
            ? "Not allowed"
            : "Failed"
    case "not_run":
      return notRun[end.by]
  }
}

export const moreWords = (left: number): string =>
  left > moreAtOnce
    ? `Show ${moreAtOnce} more of ${count(left)}`
    : `Show ${count(left)} more`

export const ruleWords: Readonly<Record<RuleState, string>> = {
  corrected: "Broken, then corrected by you",
  followed: "Followed, as the agent reports it",
  not_used: "Did not come up",
}

export const steerNames: Readonly<Record<SteerKind, string>> = {
  steered: "Steered mid-turn",
  stopped: "Stopped, then corrected",
  refused: "Said no",
  other_answer: "Picked another answer",
  changed_plan: "Changed the plan",
  undone: "Undid an edit",
}

export const placeNames = (project: string): Readonly<Record<SteerPlace, string>> => ({
  chat: "This chat",
  project,
  everywhere: "All projects",
})

export const refusalWords: Readonly<Record<Refusal, string>> = {
  unanswered: "Nessa didn’t get an answer.",
  denied: "You need permission to see this chat’s record.",
  not_offered: "This computer’s Nessa doesn’t keep a scorecard.",
}

export const sendPrompt =
  "Read these steers and tell me what I keep correcting. Group the ones that mean the same thing, and suggest a rule only where it came up more than once."
