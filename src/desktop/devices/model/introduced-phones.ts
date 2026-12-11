/**
 * Phones signed in to the owner's Nessa Cloud account that asked to pair
 * with this Mac (ADR 2111), in the window's words (read from the wire by
 * `adapters/introduced-phones.ts`), and what the Allow dialog says about
 * one. The gateway decides the facts; the person at the Mac allows or
 * declines the key the phone claimed.
 */
import {
  noticeText,
  type Approval,
  type Enrollment,
  type Outcome,
} from "../../settings/model/linked-devices"

/** A phone waiting for the owner's Allow. */
export interface IntroducedPhone {
  /** The invitation, hex. */
  readonly invitationId: string
  /** The key the phone claimed, hex: the one Allow approves. */
  readonly deviceKey: string
  readonly deviceName: string
  /** The platform as people say it: "iPhone". */
  readonly platform: string
  /** SHA-256 of the key's SubjectPublicKeyInfo, hex. */
  readonly fingerprint: string
  /** What the phone shows beside its request: "F98D 04C0 7851 5FD8". */
  readonly shortFingerprint: string
  readonly requestedAtMs: number
  readonly expiresAtMs: number
}

/** The phones in `phones` whose request was not among `seen`, by invitation. */
export function newlyWaiting(
  seen: ReadonlySet<string>,
  phones: readonly IntroducedPhone[],
): readonly IntroducedPhone[] {
  return phones.filter((phone) => !seen.has(phone.invitationId))
}

/** Whether the request's deadline has passed by `now`. */
export function requestExpired(phone: IntroducedPhone, now: number): boolean {
  return now >= phone.expiresAtMs
}

/** The phones whose request is still open by `now`: the sidebar's badge counts them. */
export function stillWaiting(
  phones: readonly IntroducedPhone[],
  now: number,
): readonly IntroducedPhone[] {
  return phones.filter((phone) => !requestExpired(phone, now))
}

/**
 * The phones the window's notice shows (`[NINTRO-009|test|notice-goes-when-closed]`):
 * each announced request still in the latest snapshot, not closed here
 * (dismissed, allowed or declined) and not past its deadline.
 */
export function phonesToNotice(
  waiting: readonly IntroducedPhone[],
  announced: ReadonlySet<string>,
  closed: ReadonlySet<string>,
  now: number,
): readonly IntroducedPhone[] {
  return stillWaiting(waiting, now).filter(
    (phone) => announced.has(phone.invitationId) && !closed.has(phone.invitationId),
  )
}

/** What the Allow dialog is doing, apart from the clock. */
export type AllowStep =
  | { readonly kind: "idle" }
  | { readonly kind: "allowing" }
  | { readonly kind: "declining" }
  | { readonly kind: "failed"; readonly sentence: string }

/** What the Allow dialog shows: its step, or that the request expired. */
export type AllowShown = AllowStep | { readonly kind: "expired" }

/** A request in flight is shown until it is answered; after that the clock decides. */
export function allowShown(
  step: AllowStep,
  phone: IntroducedPhone,
  now: number,
): AllowShown {
  if (step.kind === "allowing" || step.kind === "declining") return step
  return requestExpired(phone, now) ? { kind: "expired" } : step
}

/** How an Allow or a Decline settled: closed, or a sentence to show. */
export type AllowAnswer =
  { readonly done: true } | { readonly done: false; readonly sentence: string }

/** An Allow's answer: done once activation finished, else the existing pairing sentence. */
export function allowAnswer(outcome: Outcome<Approval>): AllowAnswer {
  if (!outcome.ok) return { done: false, sentence: noticeText[outcome.failure.kind] }
  const stopped = outcome.value.activationStopped
  if (stopped === "retryable") return { done: false, sentence: noticeText.tryAgain }
  if (stopped === "permanent") return { done: false, sentence: noticeText.pairAgain }
  return { done: true }
}

/** A Decline's answer: done, or the existing pairing sentence. */
export function declineAnswer(outcome: Outcome<Enrollment>): AllowAnswer {
  return outcome.ok
    ? { done: true }
    : { done: false, sentence: noticeText[outcome.failure.kind] }
}

/** What the Allow dialog says. */
export const allowPhoneText = {
  title: (deviceName: string) => `Allow “${deviceName}” to use this Mac?`,
  body: "It’s signed in to Nessa Cloud as you. Once allowed, it can read and send in your chats on this Mac. Only allow it if you’re setting up this iPhone now.",
  check: "Check that your iPhone shows:",
  allow: "Allow",
  decline: "Decline",
  allowing: "Allowing…",
  declining: "Declining…",
  expired: "This request expired. Ask the iPhone to try again.",
  waiting: "Wants to connect",
  review: "Review",
  dismiss: "Dismiss",
  notice: (deviceName: string) => `“${deviceName}” wants to connect`,
  noticeBody: "Check its code, then allow or decline.",
  noticesLabel: "Phones asking to connect",
} as const
