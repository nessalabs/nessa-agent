import type { AgentSource } from "./authorship"

export type Note = {
  id: string
  text: string
  author: NoteAuthor
  deliveryState: "recorded" | "pending" | "assigned" | "retired"
  retiredReason?: "expired" | "permission_lost" | "withdrawn"
  afterTurnId?: string
}

export type NoteAuthor = {
  kind: "owner" | "grant" | "agent"
  surface: string
  person?: string
  personName?: string
  you?: boolean
  agent?: AgentSource
}

export type NotePlacement<N extends Pick<Note, "afterTurnId">> = {
  before: N[]
  byExecution: Map<string, N[]>
  byWaiting: Map<string, N[]>
}

export function placeNotes<N extends Pick<Note, "afterTurnId">>(
  notes: readonly N[],
  shownExecutionIds: Iterable<string>,
  waitingExecutionIds: Iterable<string>,
): NotePlacement<N> {
  const shown = new Set(shownExecutionIds)
  const waiting = new Set(waitingExecutionIds)
  const placement: NotePlacement<N> = {
    before: [],
    byExecution: new Map(),
    byWaiting: new Map(),
  }
  for (const note of notes) {
    if (note.afterTurnId === undefined) placement.before.push(note)
    else if (shown.has(note.afterTurnId))
      placement.byExecution.set(note.afterTurnId, [
        ...(placement.byExecution.get(note.afterTurnId) ?? []),
        note,
      ])
    else if (waiting.has(note.afterTurnId))
      placement.byWaiting.set(note.afterTurnId, [
        ...(placement.byWaiting.get(note.afterTurnId) ?? []),
        note,
      ])
    else placement.before.push(note)
  }
  return placement
}

const noteAuthors: Record<NoteAuthor["kind"], string> = {
  owner: "the owner",
  grant: "someone it is shared with",
  agent: "an agent",
}

export function noteAuthorLabel(
  author: NoteAuthor,
): readonly (string | { readonly name: string })[] {
  if (!author.agent)
    return [`Note left by ${noteAuthors[author.kind]}, from `, { name: author.surface }]
  return [
    `Note left by ${noteAuthors[author.kind]}`,
    ` in chat `,
    { name: author.agent.sessionId },
    ", from ",
    { name: author.surface },
  ]
}

const retiredReasons: Record<NonNullable<Note["retiredReason"]>, string> = {
  expired: "Not delivered: expired",
  permission_lost: "Not delivered: sharing changed",
  withdrawn: "Not delivered: the issue went to another thread",
}

export function noteStateLabel(note: Pick<Note, "deliveryState" | "retiredReason">) {
  switch (note.deliveryState) {
    case "recorded":
      return null
    case "pending":
      return "Waiting for the next turn"
    case "assigned":
      return "Given to a turn"
    case "retired":
      return note.retiredReason === undefined
        ? "Not delivered"
        : retiredReasons[note.retiredReason]
  }
}
