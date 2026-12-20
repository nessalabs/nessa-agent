export const FOCUS_MS = 25 * 60 * 1000

export type FocusSession =
  | { readonly phase: "idle" }
  | { readonly phase: "running"; readonly itemId: string; readonly endsAt: number }
  | { readonly phase: "paused"; readonly itemId: string; readonly leftMs: number }
  | { readonly phase: "finished"; readonly itemId: string }

export const IDLE_FOCUS: FocusSession = { phase: "idle" }

export function remainingMs(session: FocusSession, now: number): number {
  if (session.phase === "running") return Math.max(0, session.endsAt - now)
  if (session.phase === "paused") return session.leftMs
  if (session.phase === "finished") return 0
  return FOCUS_MS
}

export function settleFocus(session: FocusSession, now: number): FocusSession {
  return session.phase === "running" && session.endsAt <= now
    ? { phase: "finished", itemId: session.itemId }
    : session
}

export function pressTimer(
  session: FocusSession,
  itemId: string,
  now: number,
): FocusSession {
  const settled = settleFocus(session, now)
  switch (settled.phase) {
    case "running":
      return { phase: "paused", itemId: settled.itemId, leftMs: settled.endsAt - now }
    case "paused":
      return { phase: "running", itemId: settled.itemId, endsAt: now + settled.leftMs }
    case "finished":
    case "idle":
      return { phase: "running", itemId, endsAt: now + FOCUS_MS }
  }
}

export function focusOnGone(
  session: FocusSession,
  liveIds: ReadonlySet<string>,
): FocusSession {
  return session.phase !== "idle" && !liveIds.has(session.itemId) ? IDLE_FOCUS : session
}
