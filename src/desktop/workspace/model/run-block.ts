import type { TerminalEntry } from "./terminal"

const shellWords: ReadonlySet<string> = new Set(["bash", "sh", "shell", "zsh", "console"])

export const runLimitBytes = 8 * 1024

export function runnableFence(language: string | undefined): boolean {
  return language !== undefined && shellWords.has(language.toLowerCase())
}

export function runCommand(
  code: string,
  language: string | undefined,
): { readonly command: string } | { readonly refused: "empty" | "too-long" } {
  const command =
    language?.toLowerCase() === "console"
      ? code
          .split("\n")
          .filter((line) => line.startsWith("$ "))
          .map((line) => line.slice(2))
          .join("\n")
      : code.replace(/\s+$/, "")
  if (!command.trim()) return { refused: "empty" }
  if (new TextEncoder().encode(command).length > runLimitBytes)
    return { refused: "too-long" }
  return { command }
}

export function runRequestBase(messageId: string, part: number, at: string): string {
  return `run ${messageId.slice(0, 200)} ${part} ${at.slice(0, 40)}`
}

export function latestRun(
  terminals: Readonly<Record<string, TerminalEntry>>,
  conversationId: string,
  base: string,
): TerminalEntry | undefined {
  let latest: TerminalEntry | undefined
  for (const terminal of Object.values(terminals)) {
    if (terminal.kind !== "run" || terminal.conversationId !== conversationId) continue
    if (!terminal.requestId.startsWith(`${base} #`)) continue
    if (!latest || terminal.startedAtMs > latest.startedAtMs) latest = terminal
  }
  return latest
}

export function runRequestId(base: string, attempt: string): string {
  return `${base} #${attempt}`
}

export function durationWords(ms: number): string {
  const seconds = Math.max(0, ms) / 1000
  if (seconds < 10) return `${seconds.toFixed(1)}s`
  if (seconds < 60) return `${Math.round(seconds)}s`
  const minutes = Math.floor(seconds / 60)
  return `${minutes}m ${Math.round(seconds - minutes * 60)}s`
}

export function runEndWords(terminal: TerminalEntry): string | undefined {
  if (terminal.state !== "exited") return undefined
  const status =
    terminal.exitStatus === undefined ? "ended" : `exit ${terminal.exitStatus}`
  if (terminal.endedAtMs === undefined) return status
  return `${status} · ${durationWords(terminal.endedAtMs - terminal.startedAtMs)}`
}

export type RunBox = "whole" | "printed"

export function nextRunBox(
  box: RunBox,
  now: {
    readonly running: boolean
    readonly shut: boolean
    readonly pointerInChat: boolean
  },
): RunBox {
  if (now.shut) return "printed"
  if (now.running) return "whole"
  return box === "whole" && now.pointerInChat ? "whole" : "printed"
}
