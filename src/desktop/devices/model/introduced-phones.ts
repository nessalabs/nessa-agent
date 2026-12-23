import type { Approval, Enrollment, Outcome } from "../../settings/model/linked-devices"
import { noticeText } from "../../settings/model/linked-device-words"

export interface IntroducedPhone {
  readonly invitationId: string
  readonly deviceKey: string
  readonly deviceName: string
  readonly platform: string
  readonly fingerprint: string
  readonly shortFingerprint: string
  readonly requestedAtMs: number
  readonly expiresAtMs: number
}

export function newlyWaiting(
  seen: ReadonlySet<string>,
  phones: readonly IntroducedPhone[],
): readonly IntroducedPhone[] {
  return phones.filter((phone) => !seen.has(phone.invitationId))
}

export function requestExpired(phone: IntroducedPhone, now: number): boolean {
  return now >= phone.expiresAtMs
}

export function stillWaiting(
  phones: readonly IntroducedPhone[],
  now: number,
): readonly IntroducedPhone[] {
  return phones.filter((phone) => !requestExpired(phone, now))
}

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

export type AllowStep =
  | { readonly kind: "idle" }
  | { readonly kind: "allowing" }
  | { readonly kind: "declining" }
  | { readonly kind: "failed"; readonly sentence: string }

export type AllowShown = AllowStep | { readonly kind: "expired" }

export function allowShown(
  step: AllowStep,
  phone: IntroducedPhone,
  now: number,
): AllowShown {
  if (step.kind === "allowing" || step.kind === "declining") return step
  return requestExpired(phone, now) ? { kind: "expired" } : step
}

export type AllowAnswer =
  { readonly done: true } | { readonly done: false; readonly sentence: string }

export function allowAnswer(outcome: Outcome<Approval>): AllowAnswer {
  if (!outcome.ok) return { done: false, sentence: noticeText[outcome.failure.kind] }
  const stopped = outcome.value.activationStopped
  if (stopped === "retryable") return { done: false, sentence: noticeText.tryAgain }
  if (stopped === "permanent") return { done: false, sentence: noticeText.pairAgain }
  return { done: true }
}

export function declineAnswer(outcome: Outcome<Enrollment>): AllowAnswer {
  return outcome.ok
    ? { done: true }
    : { done: false, sentence: noticeText[outcome.failure.kind] }
}

export const allowPhoneText = {
  title: (deviceName: string) => `Allow “${deviceName}” to use this Mac?`,
  body: "Once allowed, it can read and send in your chats on this Mac. Allow it only if you’re setting up this iPhone now.",
  check: "Check that your iPhone shows:",
  allow: "Allow",
  decline: "Decline",
  allowing: "Allowing…",
  declining: "Declining…",
  expired: "This request expired. Ask the iPhone to try again.",
  requested: (when: string) => `Requested ${when}`,
  review: "Review",
  dismiss: "Dismiss",
  notice: (deviceName: string) => `“${deviceName}” wants to connect`,
  noticeBody: "Check its code, then allow or decline.",
  noticesLabel: "Phones asking to connect",
} as const
