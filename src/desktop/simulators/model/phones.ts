export type PhonePower = "off" | "starting" | "on" | "stopping"

export interface Phone {
  readonly phoneId: string
  readonly name: string
  readonly system: string
  readonly power: PhonePower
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

export const isTablet = ({ name }: Pick<Phone, "name">) => /^iPad/i.test(name)

export const hasHomeButton = ({ name }: Pick<Phone, "name">) =>
  /iPhone (SE|[678])\b/i.test(name)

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
