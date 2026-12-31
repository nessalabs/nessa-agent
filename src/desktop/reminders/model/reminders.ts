export type Reminders = ReadonlyMap<string, number | null>

export type ReminderPhase = "none" | "aside" | "due"

export function phaseOf(
  reminders: Reminders,
  sessionId: string,
  now: number,
): ReminderPhase {
  const until = reminders.get(sessionId)
  if (until === undefined) return "none"
  return until !== null && until <= now ? "due" : "aside"
}

export function dueNow(reminders: Reminders, now: number): readonly string[] {
  return [...reminders.keys()].filter((id) => phaseOf(reminders, id, now) === "due")
}

export interface ReminderPicture {
  readonly revision: number
  readonly items: Reminders
}

export interface ReminderAsk {
  readonly requestId: string
  readonly gatewayId: string
  readonly rawId: string
  readonly change:
    { readonly kind: "set"; readonly until: number | null } | { readonly kind: "clear" }
}

interface WaitingAsk extends ReminderAsk {
  readonly answeredAt: number | null
}

export interface ReminderChanges {
  readonly kept: ReadonlyMap<string, ReminderPicture>
  readonly waiting: readonly WaitingAsk[]
}

export const nothingKnown: ReminderChanges = { kept: new Map(), waiting: [] }

export function pictured(
  changes: ReminderChanges,
  gatewayId: string,
  picture: ReminderPicture | null,
): ReminderChanges {
  const kept = new Map(changes.kept)
  if (picture) kept.set(gatewayId, picture)
  else kept.delete(gatewayId)
  return {
    kept,
    waiting: changes.waiting.filter(
      (each) =>
        each.gatewayId !== gatewayId ||
        (picture !== null &&
          (each.answeredAt === null || each.answeredAt > picture.revision)),
    ),
  }
}

export function asked(changes: ReminderChanges, ask: ReminderAsk): ReminderChanges {
  return { ...changes, waiting: [...changes.waiting, { ...ask, answeredAt: null }] }
}

export function refused(changes: ReminderChanges, requestId: string): ReminderChanges {
  return {
    ...changes,
    waiting: changes.waiting.filter((each) => each.requestId !== requestId),
  }
}

export function answered(
  changes: ReminderChanges,
  requestId: string,
  revision: number,
): ReminderChanges {
  return {
    ...changes,
    waiting: changes.waiting.flatMap((each) => {
      if (each.requestId !== requestId) return [each]
      const known = changes.kept.get(each.gatewayId)
      return known && known.revision >= revision
        ? []
        : [{ ...each, answeredAt: revision }]
    }),
  }
}

export function shownReminders(
  { kept, waiting }: ReminderChanges,
  knownAs: (gatewayId: string, rawId: string) => string,
  runsOn: (sessionId: string) => { readonly gatewayId: string },
): Reminders {
  const at = new Map([...kept].map(([id, { items }]) => [id, new Map(items)] as const))
  for (const { gatewayId, rawId, change } of waiting) {
    const items = at.get(gatewayId)
    if (change.kind === "set") items?.set(rawId, change.until)
    else items?.delete(rawId)
  }
  const shown = new Map<string, number | null>()
  for (const [gatewayId, items] of at)
    for (const [rawId, until] of items) {
      const sessionId = knownAs(gatewayId, rawId)
      if (!shown.has(sessionId) || runsOn(sessionId).gatewayId === gatewayId)
        shown.set(sessionId, until)
    }
  return shown
}
