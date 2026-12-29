import type { Approval, Outcome } from "../../settings/model/linked-devices"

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
  closed: ReadonlySet<string>,
  now: number,
): readonly IntroducedPhone[] {
  return stillWaiting(waiting, now).filter((phone) => !closed.has(phone.invitationId))
}

export type AllowStep =
  | { readonly kind: "idle" }
  | { readonly kind: "allowing" }
  | { readonly kind: "declining" }
  | { readonly kind: "failed"; readonly sentence: string }
  | { readonly kind: "unsaved" }

export type AllowShown = AllowStep | { readonly kind: "expired" }

export function allowShown(
  step: AllowStep,
  phone: IntroducedPhone,
  now: number,
): AllowShown {
  if (step.kind !== "idle" && step.kind !== "failed") return step
  return requestExpired(phone, now) ? { kind: "expired" } : step
}

export function allowed(outcome: Outcome<Approval>): boolean {
  return outcome.ok && outcome.value.activationStopped === undefined
}

export const allowPhoneText = {
  title: (deviceName: string) => `Allow “${deviceName}” to use this Mac?`,
  body: "Once allowed, it can read and send in your chats on this Mac. Allow it only if you’re setting up this iPhone now.",
  check: "Check that your iPhone shows:",
  allow: "Allow",
  decline: "Decline",
  allowedTitle: (deviceName: string) => `“${deviceName}” is allowed`,
  alwaysUnsaved:
    "The choice couldn’t be saved, so Nessa will ask again. You can turn it on in Settings › Devices.",
  close: "Close",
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
