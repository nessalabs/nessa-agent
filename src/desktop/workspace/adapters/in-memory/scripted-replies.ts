import type { ApprovalScope } from "../../application/ports"
import type { Part } from "../../model/transcript"

export const scriptTiming = {
  readingMs: 900,
  answerMs: 1600,
  stepMs: 38,
  wordsPerStep: 2,
  commandMs: 2400,
} as const

export interface ScriptedNow {
  readonly thinking: string
  readonly reading: string
  readonly writing: string
}

export function replyTo(
  text: string,
  channel: string,
): { steps: readonly Part[]; text: string; now: ScriptedNow } {
  const ask = text.trim().replace(/[.?!]+$/, "")
  const topic =
    ask.length > 60 ? "this" : `“${ask.charAt(0).toLowerCase()}${ask.slice(1)}”`
  return {
    now: {
      thinking: `Thinking about ${topic}`,
      reading: `Reading what #${channel} already has around ${topic}`,
      writing: `Writing a short plan for ${topic}`,
    },
    steps: [
      {
        kind: "step",
        step: "search",
        label: "Searched the workspace",
        detail: "4 results",
      },
    ],
    text: `On it. I’ll start by reading what #${channel} already has around ${topic}, then come back with a short plan before I change anything. If it touches more than a couple of files, I’ll ask first.`,
  }
}

export function runningNow(command: string): string {
  return `Running ${command.split(" ").slice(0, 2).join(" ")}, as you allowed`
}

export function approvedReply(
  command: string,
  scope: ApprovalScope,
): { parts: readonly Part[]; preview: string } {
  const preview =
    scope === "always"
      ? "That passed cleanly. I won’t ask before running it again."
      : "That passed cleanly. The change is ready for review whenever you are."
  return {
    parts: [
      { kind: "step", step: "run", label: "Ran", detail: command },
      { kind: "text", text: preview },
    ],
    preview,
  }
}

export function deniedReply(command: string): {
  parts: readonly Part[]
  preview: string
} {
  const preview = `Okay — I won’t run it. Everything else is in place; you can run it yourself with \`${command}\`.`
  return { parts: [{ kind: "text", text: preview }], preview }
}
