import {
  bounds,
  type TerminalResumeState,
  type TerminalSummary,
} from "../../generated/product.js"

export function terminal({ programStatus: status }: TerminalSummary): void {
  if (
    (status?.kind !== undefined && status.state !== "blocked") ||
    (status?.progress !== undefined &&
      status.state !== "working" &&
      status.state !== "blocked")
  )
    throw new Error("Invalid terminal")
}

export function terminalResumeState(answer: TerminalResumeState): void {
  if (answer.more && answer.saved.length !== bounds.maxSavedTerminalPrograms)
    throw new Error("Invalid terminal resume settings response")
}

const ticketPattern = /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/

export function previewTicket(answer: unknown): void {
  const ticket =
    typeof answer === "object" && answer !== null && Object.hasOwn(answer, "ticket")
      ? Reflect.get(answer, "ticket")
      : undefined
  if (typeof ticket !== "string" || !ticketPattern.test(ticket))
    throw new Error("Invalid gateway preview ticket")
}
