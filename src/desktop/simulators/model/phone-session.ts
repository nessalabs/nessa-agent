import {
  comesWithStart,
  phoneShown,
  type MissingPart,
  type Phone,
  type PhoneInstall,
  type PhonePower,
  type PhonesListed,
  type StartsWith,
} from "./phones"

interface Starting {
  readonly begun: readonly StartsWith[]
}

export interface PhoneSession {
  readonly listed?: PhonesListed
  readonly refused?: "denied" | "unanswered"
  readonly picked?: string
  readonly starting?: Starting
  readonly stopping?: string
  readonly trouble?: string
}

export type PhoneEvent =
  | { readonly type: "listed"; readonly listed: PhonesListed }
  | { readonly type: "refused"; readonly why: "denied" | "unanswered" }
  | { readonly type: "picked"; readonly phoneId: string }
  | { readonly type: "beside" }
  | { readonly type: "start" }
  | { readonly type: "began"; readonly part: StartsWith }
  | { readonly type: "started" }
  | { readonly type: "stop"; readonly phoneId: string }
  | { readonly type: "stopped" }
  | { readonly type: "failed"; readonly words: string }
  | { readonly type: "worked" }

export const newPhoneSession: PhoneSession = {}

const without = <Key extends keyof PhoneSession>(
  session: PhoneSession,
  ...keys: readonly Key[]
): Omit<PhoneSession, Key> => {
  const rest = { ...session }
  for (const key of keys) delete rest[key]
  return rest
}

function afterList(session: PhoneSession, listed: PhonesListed): PhoneSession {
  const next = { ...without(session, "refused"), listed }
  if (!session.starting) return next
  const { missing, install } = listed
  if (missing && !comesWithStart(missing)) return without(next, "starting")
  const failed =
    install?.failed !== undefined &&
    comesWithStart(install.part) &&
    session.starting.begun.includes(install.part)
  return failed ? { ...without(next, "starting"), trouble: install.failed } : next
}

export function phoneSession(session: PhoneSession, event: PhoneEvent): PhoneSession {
  switch (event.type) {
    case "listed":
      return afterList(session, event.listed)
    case "refused":
      return event.why === "unanswered" && session.listed
        ? session
        : { ...session, refused: event.why }
    case "picked":
      return { ...without(session, "starting", "trouble"), picked: event.phoneId }
    case "beside":
      return session.starting ? session : without(session, "picked")
    case "start":
      return { ...without(session, "trouble"), starting: { begun: [] } }
    case "began":
      return session.starting
        ? {
            ...session,
            starting: { begun: [...session.starting.begun, event.part] },
          }
        : session
    case "started":
      return without(session, "starting", "trouble")
    case "stop":
      return { ...without(session, "starting", "trouble"), stopping: event.phoneId }
    case "stopped":
      return without(session, "stopping")
    case "failed":
      return { ...without(session, "starting", "stopping"), trouble: event.words }
    case "worked":
      return session.trouble === undefined ? session : without(session, "trouble")
  }
}

export type NextStep =
  | { readonly do: "install"; readonly part: StartsWith }
  | { readonly do: "start"; readonly phoneId: string }

export function nextStep(
  { listed, starting, picked }: PhoneSession,
  beside: string | undefined,
): NextStep | undefined {
  if (!starting || !listed) return undefined
  const { missing, install } = listed
  if (comesWithStart(missing)) {
    const runs = install !== undefined && install.failed === undefined
    return runs || starting.begun.includes(missing)
      ? undefined
      : { do: "install", part: missing }
  }
  if (missing) return undefined
  const phone = phoneShown(listed.phones, picked, beside)
  return phone && { do: "start", phoneId: phone.phoneId }
}

export type PhonesShown =
  | { readonly kind: "looking" }
  | { readonly kind: "refused"; readonly why: "denied" | "unanswered" }
  | {
      readonly kind: "setup"
      readonly missing: Exclude<MissingPart, StartsWith>
      readonly install?: PhoneInstall
      readonly freeMegabytes?: number
    }
  | {
      readonly kind: "phone"
      readonly phone?: Phone
      readonly power: PhonePower
      readonly install?: PhoneInstall
    }

export function phonesShown(
  session: PhoneSession,
  beside: string | undefined,
): PhonesShown {
  const { listed, refused, starting, stopping, picked } = session
  if (refused) return { kind: "refused", why: refused }
  if (!listed) return { kind: "looking" }
  const { missing, install, freeMegabytes, phones } = listed
  if (missing && !comesWithStart(missing)) {
    const own = install?.part === "system" ? { install } : {}
    const free = freeMegabytes === undefined ? {} : { freeMegabytes }
    return { kind: "setup", missing, ...own, ...free }
  }
  const phone = phoneShown(phones, picked, beside)
  if (starting) {
    const own = install && comesWithStart(install.part) ? { install } : {}
    return { kind: "phone", ...(phone ? { phone } : {}), power: "starting", ...own }
  }
  if (!phone) return { kind: "phone", power: "off" }
  const power = stopping === phone.phoneId ? "stopping" : phone.power
  return { kind: "phone", phone, power }
}

export function isUnderWay(shown: PhonesShown): boolean {
  switch (shown.kind) {
    case "looking":
    case "refused":
      return true
    case "setup":
      return shown.install !== undefined && shown.install.failed === undefined
    case "phone":
      return shown.power === "starting" || shown.power === "stopping"
  }
}
