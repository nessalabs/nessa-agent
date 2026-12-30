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

export interface Trouble {
  readonly words: string
  readonly reason?: string
  readonly isTouchOff?: boolean
  readonly phoneId?: string
}

interface Starting {
  readonly phoneId?: string
  readonly isAlreadyOn?: boolean
  readonly installing?: { readonly part: StartsWith; readonly isAccepted: boolean }
}

export interface PhoneSession {
  readonly listed?: PhonesListed
  readonly refused?: "denied" | "unanswered"
  readonly picked?: string
  readonly placing?: readonly string[]
  readonly starting?: Starting
  readonly stopping?: string
  readonly repairing?: string
  readonly trouble?: Trouble
  readonly touchOff?: Trouble
}

export type PhoneEvent =
  | { readonly type: "listed"; readonly listed: PhonesListed }
  | { readonly type: "refused"; readonly why: "denied" | "unanswered" }
  | { readonly type: "picked"; readonly phoneId: string }
  | { readonly type: "placing"; readonly phoneId: string }
  | { readonly type: "notPlaced"; readonly phoneId: string; readonly trouble: Trouble }
  | { readonly type: "beside"; readonly phoneId?: string }
  | { readonly type: "start"; readonly phoneId?: string; readonly isAlreadyOn?: boolean }
  | { readonly type: "chosen"; readonly phoneId: string }
  | { readonly type: "began"; readonly part: StartsWith }
  | { readonly type: "accepted" }
  | { readonly type: "started" }
  | { readonly type: "notStarted"; readonly trouble: Trouble }
  | { readonly type: "stop"; readonly phoneId: string }
  | { readonly type: "stopped"; readonly phoneId: string; readonly trouble?: Trouble }
  | {
      readonly type: "troubled"
      readonly trouble: Trouble
      readonly phoneId?: string
    }
  | { readonly type: "repair"; readonly phoneId: string }
  | { readonly type: "repaired"; readonly phoneId: string; readonly trouble?: Trouble }
  | { readonly type: "worked"; readonly isTouchOn: boolean }

export const newPhoneSession: PhoneSession = {}

const without = <Key extends keyof PhoneSession>(
  session: PhoneSession,
  ...keys: readonly Key[]
): Omit<PhoneSession, Key> => {
  const rest = { ...session }
  for (const key of keys) delete rest[key]
  return rest
}

const notInstalled: Readonly<Record<StartsWith, string>> = {
  phone: "The phone wasn’t added",
  helper: "The phone’s helper wasn’t installed",
}

function afterList(session: PhoneSession, listed: PhonesListed): PhoneSession {
  const next = { ...without(session, "refused"), listed }
  if (!session.starting) return next
  const { missing, install } = listed
  if (missing && !comesWithStart(missing)) return without(next, "starting")
  const { installing, isAlreadyOn } = session.starting
  if (isAlreadyOn && !missing) return without(next, "starting")
  if (!installing?.isAccepted || missing !== installing.part) return next
  if (install && install.failed === undefined) return next
  const reason = install?.part === installing.part ? install.failed : undefined
  const trouble = { words: notInstalled[installing.part], ...(reason ? { reason } : {}) }
  return { ...without(next, "starting"), trouble }
}

const withoutPlacing = (session: PhoneSession, phoneId: string): PhoneSession =>
  session.placing
    ? { ...session, placing: session.placing.filter((one) => one !== phoneId) }
    : session

function afterBeside(session: PhoneSession, phoneId: string | undefined): PhoneSession {
  if (phoneId === undefined) return session
  const placing = session.placing ?? []
  const own = placing.indexOf(phoneId)
  if (own >= 0) return { ...session, placing: placing.slice(own + 1) }
  const isOther = (told?: Trouble) =>
    told?.phoneId !== undefined && told.phoneId !== phoneId
  const still = isOther(session.trouble) ? without(session, "trouble") : session
  const kept = isOther(session.touchOff) ? without(still, "touchOff") : still
  const other = kept.repairing === phoneId ? kept : without(kept, "repairing")
  return other.starting ? other : without(other, "picked")
}

export const standsBeside = (
  { placing }: PhoneSession,
  beside: string | undefined,
): string | undefined => placing?.at(-1) ?? beside

export function phoneSession(session: PhoneSession, event: PhoneEvent): PhoneSession {
  switch (event.type) {
    case "listed":
      return afterList(session, event.listed)
    case "refused":
      return event.why === "unanswered" && session.listed
        ? session
        : { ...session, refused: event.why }
    case "picked":
      return {
        ...without(session, "starting", "trouble", "touchOff", "repairing"),
        picked: event.phoneId,
      }
    case "placing":
      return session.placing?.at(-1) === event.phoneId
        ? session
        : { ...session, placing: [...(session.placing ?? []), event.phoneId] }
    case "notPlaced":
      return { ...withoutPlacing(session, event.phoneId), trouble: event.trouble }
    case "beside":
      return afterBeside(session, event.phoneId)
    case "start": {
      const { phoneId, isAlreadyOn } = event
      const starting = {
        ...(phoneId === undefined ? {} : { phoneId }),
        ...(isAlreadyOn ? { isAlreadyOn } : {}),
      }
      return { ...without(session, "trouble", "touchOff"), starting }
    }
    case "chosen":
      return session.starting
        ? { ...session, starting: { phoneId: event.phoneId } }
        : session
    case "began": {
      const installing = { part: event.part, isAccepted: false }
      return session.starting
        ? { ...session, starting: { ...session.starting, installing } }
        : session
    }
    case "accepted": {
      const { starting } = session
      if (!starting?.installing) return session
      const installing = { ...starting.installing, isAccepted: true }
      return { ...session, starting: { ...starting, installing } }
    }
    case "started": {
      const picked = session.starting?.phoneId ?? session.picked
      const rest = without(session, "starting", "trouble", "touchOff")
      return picked === undefined ? rest : { ...rest, picked }
    }
    case "notStarted":
      return { ...without(session, "starting"), trouble: event.trouble }
    case "stop":
      return {
        ...without(session, "starting", "trouble", "touchOff"),
        stopping: event.phoneId,
      }
    case "stopped": {
      const placed = withoutPlacing(session, event.phoneId)
      const rest =
        session.stopping === event.phoneId ? without(placed, "stopping") : placed
      return event.trouble ? { ...rest, trouble: event.trouble } : rest
    }
    case "troubled": {
      const of = event.phoneId === undefined ? {} : { phoneId: event.phoneId }
      const trouble = { ...event.trouble, ...of }
      return trouble.isTouchOff
        ? { ...without(session, "trouble"), touchOff: trouble }
        : { ...session, trouble }
    }
    case "repair":
      return { ...without(session, "trouble", "touchOff"), repairing: event.phoneId }
    case "repaired": {
      if (session.repairing !== event.phoneId) return session
      const rest = without(session, "repairing")
      if (event.trouble)
        return {
          ...rest,
          touchOff: { ...event.trouble, isTouchOff: true, phoneId: event.phoneId },
        }
      return without(rest, "touchOff")
    }
    case "worked": {
      const isTouchBack = session.touchOff !== undefined && event.isTouchOn
      if (!session.trouble && !isTouchBack) return session
      return isTouchBack
        ? without(session, "trouble", "touchOff")
        : without(session, "trouble")
    }
  }
}

const lacksHelper = ({ listed }: PhoneSession, phone: Phone) =>
  phone.power === "on" && listed?.missing === "helper"

export function onWithoutHelper(
  session: PhoneSession,
  beside: string | undefined,
): string | undefined {
  const { listed, starting, stopping, trouble, touchOff, picked } = session
  if (!listed || starting || trouble || touchOff) return undefined
  const phone = phoneShown(listed.phones, picked, beside)
  return phone && phone.phoneId !== stopping && lacksHelper(session, phone)
    ? phone.phoneId
    : undefined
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
    return runs || starting.installing?.part === missing
      ? undefined
      : { do: "install", part: missing }
  }
  if (missing) return undefined
  const phoneId = starting.phoneId ?? phoneShown(listed.phones, picked, beside)?.phoneId
  return phoneId === undefined ? undefined : { do: "start", phoneId }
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
      readonly isAlreadyOn?: boolean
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
  const phone = phoneShown(phones, starting?.phoneId ?? picked, beside)
  if (starting) {
    const own = install && comesWithStart(install.part) ? { install } : {}
    const already = starting.isAlreadyOn ? { isAlreadyOn: true } : {}
    return {
      kind: "phone",
      ...(phone ? { phone } : {}),
      power: "starting",
      ...own,
      ...already,
    }
  }
  if (!phone) return { kind: "phone", power: "off" }
  if (stopping === phone.phoneId) return { kind: "phone", phone, power: "stopping" }
  if (!lacksHelper(session, phone)) return { kind: "phone", phone, power: phone.power }
  return session.trouble || session.touchOff
    ? { kind: "phone", phone, power: "off" }
    : { kind: "phone", phone, power: "starting", isAlreadyOn: true }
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
