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
  readonly isTouchLost?: boolean
  readonly installing?: { readonly part: StartsWith; readonly isAccepted: boolean }
}

export interface PhoneSession {
  readonly listed?: PhonesListed
  readonly refused?: "denied" | "unanswered"
  readonly picked?: string
  readonly placing?: readonly string[]
  readonly starting?: Starting
  readonly stopping?: string
  readonly ready?: string
  readonly touchLost?: number
  readonly trouble?: Trouble
}

export type PhoneEvent =
  | { readonly type: "listed"; readonly listed: PhonesListed }
  | { readonly type: "refused"; readonly why: "denied" | "unanswered" }
  | { readonly type: "picked"; readonly phoneId: string }
  | { readonly type: "placing"; readonly phoneId: string }
  | { readonly type: "notPlaced"; readonly phoneId: string; readonly trouble: Trouble }
  | { readonly type: "beside"; readonly phoneId?: string }
  | { readonly type: "start"; readonly phoneId?: string; readonly isAlreadyOn?: boolean }
  | { readonly type: "cameOn" }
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
  | { readonly type: "worked"; readonly isTouchOn: boolean }

export const newPhoneSession: PhoneSession = {}

const mostLost = 2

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

const isOn = ({ phones }: PhonesListed, phoneId: string | undefined) =>
  phones.some((phone) => phone.phoneId === phoneId && phone.power === "on")

function afterList(session: PhoneSession, listed: PhonesListed): PhoneSession {
  const kept = isOn(listed, session.ready) ? session : without(session, "ready")
  const next = { ...without(kept, "refused"), listed }
  if (!session.starting) return next
  const { missing, install } = listed
  if (missing && !comesWithStart(missing)) return without(next, "starting")
  const { installing, isAlreadyOn, phoneId } = session.starting
  if (isAlreadyOn && !missing && !isOn(listed, phoneId)) return without(next, "starting")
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
  const of = session.trouble?.phoneId
  const kept = of === undefined || of === phoneId ? session : without(session, "trouble")
  return kept.starting ? kept : without(kept, "picked")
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
        ...without(session, "starting", "trouble", "touchLost"),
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
        ...(isAlreadyOn && session.touchLost ? { isTouchLost: true } : {}),
      }
      return { ...without(session, "trouble", "ready"), starting }
    }
    case "cameOn":
      return session.starting
        ? { ...session, starting: { ...session.starting, isAlreadyOn: true } }
        : session
    case "chosen":
      return session.starting
        ? { ...session, starting: { ...session.starting, phoneId: event.phoneId } }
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
      const rest = without(session, "starting", "trouble")
      return picked === undefined ? rest : { ...rest, picked, ready: picked }
    }
    case "notStarted":
      return { ...without(session, "starting"), trouble: event.trouble }
    case "stop":
      return {
        ...without(session, "starting", "trouble", "touchLost"),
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
      if (!trouble.isTouchOff) return { ...session, trouble }
      const touchLost = (session.touchLost ?? 0) + 1
      const rest = without(session, "trouble", "ready")
      return touchLost > mostLost
        ? { ...without(rest, "touchLost"), trouble }
        : { ...rest, touchLost }
    }
    case "worked": {
      if (!session.trouble && !(event.isTouchOn && session.touchLost)) return session
      const rest = without(session, "trouble")
      return event.isTouchOn ? without(rest, "touchLost") : rest
    }
  }
}

const isUnready = ({ ready }: PhoneSession, phone: Phone) =>
  phone.power === "on" && phone.phoneId !== ready

export function onButUnready(
  session: PhoneSession,
  beside: string | undefined,
): string | undefined {
  const { listed, starting, stopping, trouble, picked } = session
  if (!listed || starting || trouble) return undefined
  if (listed.missing && !comesWithStart(listed.missing)) return undefined
  const phone = phoneShown(listed.phones, picked, beside)
  return phone && phone.phoneId !== stopping && isUnready(session, phone)
    ? phone.phoneId
    : undefined
}

export type NextStep =
  | { readonly do: "install"; readonly part: StartsWith }
  | { readonly do: "start"; readonly phoneId: string; readonly isAlreadyOn: boolean }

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
  return phoneId === undefined
    ? undefined
    : { do: "start", phoneId, isAlreadyOn: starting.isAlreadyOn === true }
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
      readonly isTouchLost?: boolean
    }

export function phonesShown(
  session: PhoneSession,
  beside: string | undefined,
): PhonesShown {
  const { listed, refused, starting, stopping, picked, touchLost } = session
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
    const lost = starting.isTouchLost ? { isTouchLost: true } : {}
    return {
      kind: "phone",
      ...(phone ? { phone } : {}),
      power: "starting",
      ...own,
      ...already,
      ...lost,
    }
  }
  if (!phone) return { kind: "phone", power: "off" }
  if (stopping === phone.phoneId) return { kind: "phone", phone, power: "stopping" }
  if (!isUnready(session, phone)) return { kind: "phone", phone, power: phone.power }
  if (session.trouble) return { kind: "phone", phone, power: "off" }
  const lost = touchLost ? { isTouchLost: true } : {}
  return { kind: "phone", phone, power: "starting", isAlreadyOn: true, ...lost }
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
