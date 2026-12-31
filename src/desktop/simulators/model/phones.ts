export type PhonePower = "off" | "starting" | "on" | "stopping"

export interface PhoneModel {
  readonly name: string
  readonly width: number
  readonly height: number
  readonly folds: boolean
}

export interface Phone {
  readonly phoneId: string
  readonly name: string
  readonly system: string
  readonly power: PhonePower
  readonly model?: PhoneModel
}

export type MissingPart =
  | "mac"
  | "silicon"
  | "macos"
  | "xcode"
  | "xcode_opened"
  | "system"
  | "phone"
  | "node"
  | "helper"

export type InstallPart = "system" | "phone" | "helper"

export interface PhoneInstall {
  readonly part: InstallPart
  readonly percent?: number
  readonly failed?: string
}

export interface PhonesListed {
  readonly phones: readonly Phone[]
  readonly missing?: MissingPart
  readonly install?: PhoneInstall
  readonly freeMegabytes?: number
}

export type StartsWith = "phone" | "helper"

export const comesWithStart = (
  part: MissingPart | InstallPart | undefined,
): part is StartsWith => part === "phone" || part === "helper"

type Named = Pick<Phone, "name" | "model">

const modelName = ({ name, model }: Named) => model?.name ?? name

export const isTablet = (phone: Named) => /^iPad/i.test(modelName(phone))

export const hasHomeButton = (phone: Named) =>
  /iPhone (SE|[678])\b/i.test(modelName(phone))

const usual = {
  phone: { width: 1_206, height: 2_622 },
  tablet: { width: 1_668, height: 2_420 },
}

export function shapeOf(phone: Named | undefined): {
  readonly width: number
  readonly height: number
} {
  return phone?.model ?? (phone && isTablet(phone) ? usual.tablet : usual.phone)
}

export function phoneShown(
  phones: readonly Phone[],
  picked: string | undefined,
  beside: string | undefined,
): Phone | undefined {
  const named = (phoneId: string | undefined) =>
    phones.find((phone) => phone.phoneId === phoneId)
  return (
    named(picked) ??
    named(beside) ??
    phones.find(({ power }) => power === "on" || power === "starting") ??
    phones.find((phone) => !isTablet(phone)) ??
    phones[0]
  )
}

export const phoneToWatch = (
  { phones, missing }: PhonesListed,
  phoneId: string,
): Phone | undefined =>
  missing === "helper"
    ? undefined
    : phones.find((phone) => phone.phoneId === phoneId && phone.power === "on")
