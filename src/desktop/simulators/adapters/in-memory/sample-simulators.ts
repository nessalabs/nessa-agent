import { simulatorBounds } from "@nessa/client/internal"
import type { PictureReader, SimulatorsSource } from "../../application/ports"
import { degreesOf, heldUpright, type Held } from "../../model/held"
import type { Look } from "../../model/look"
import type { PhoneInput } from "../../model/phone-inputs"
import {
  hasHomeButton,
  isTablet,
  type InstallPart,
  type Phone,
  type PhonesListed,
} from "../../model/phones"
import { samplePicture, sampleThings, type SampleScreen } from "./sample-picture"

export const samplePhones: readonly Phone[] = [
  { phoneId: "17", name: "iPhone 17", system: "iOS 27.0", power: "off" },
  { phoneId: "17-pro", name: "iPhone 17 Pro", system: "iOS 27.0", power: "off" },
  { phoneId: "17-max", name: "iPhone 17 Pro Max", system: "iOS 27.0", power: "off" },
  {
    phoneId: "duo",
    name: "iPhone Duo",
    system: "iOS 27.0",
    power: "off",
    model: { name: "iPhone Duo", width: 1_398, height: 2_034, folds: true },
  },
  { phoneId: "pad", name: "iPad Pro 11-inch", system: "iOS 27.0", power: "off" },
]

const newScreen: Omit<SampleScreen, "shape" | "turn"> = { typed: "", locked: false }

function screenAfter(screen: SampleScreen, input: PhoneInput): SampleScreen {
  switch (input.kind) {
    case "fold":
    case "turn":
      return screen
    case "touch":
      return { ...screen, touched: input.at }
    case "type":
    case "paste":
      return { ...screen, typed: screen.typed + input.text }
    case "press":
      switch (input.button) {
        case "delete":
          return { ...screen, typed: screen.typed.slice(0, -1) }
        case "side":
          return { ...screen, locked: !screen.locked }
        case "home":
        case "return":
          return { ...screen, touched: undefined, ...newScreen }
      }
  }
}

export interface SampleMac extends Partial<PhonesListed> {
  readonly losesTouch?: boolean
}

const withOn = (phoneId: string) =>
  samplePhones.map((phone) =>
    phone.phoneId === phoneId ? { ...phone, power: "on" as const } : phone,
  )

const macs: Readonly<Record<string, SampleMac>> = {
  duo: { phones: withOn("duo") },
  "touch-off": { losesTouch: true },
  "no-helper": { phones: withOn("17"), missing: "helper" },
  "no-system": { phones: [], missing: "system", freeMegabytes: 98_000 },
}

export function sampleMacFor(search: string): SampleMac {
  const name = new URLSearchParams(search).get("simulatorsOn")
  if (name === null) return {}
  if (!Object.hasOwn(macs, name))
    throw new Error(
      `No sample is named simulatorsOn=${name}. Pick one of: ${Object.keys(macs).join(", ")}`,
    )
  return macs[name] ?? {}
}

export function sampleSimulators({
  after,
  mac = {},
  startMs = 1_800,
  held: startHeld = {},
}: {
  after: (ms: number, run: () => void) => unknown
  mac?: SampleMac
  startMs?: number
  held?: Partial<Held>
}): SimulatorsSource {
  const { losesTouch = false, ...told } = mac
  let touch: "on" | "off" | "goes-off" = losesTouch ? "goes-off" : "on"
  let listed: PhonesListed = { phones: samplePhones, ...told }
  const screens = new Map<string, SampleScreen>()
  const looks = new Map<string, Look>()
  const helds = new Map<string, Held>()
  const readers = new Map<PictureReader, string>()
  let touches = 0
  const done = async () => ({ ok: true, value: undefined }) as const
  const turn = (phoneId: string, power: Phone["power"]) => {
    const phones = listed.phones.map((phone) =>
      phone.phoneId === phoneId ? { ...phone, power } : phone,
    )
    listed = { ...listed, phones }
  }
  const lookOf = (phoneId: string): Look =>
    looks.get(phoneId) ?? { appearance: "light", textSize: "large" }
  const heldOf = (phoneId: string): Held => {
    const folds = listed.phones.find((each) => each.phoneId === phoneId)?.model?.folds
    return (
      helds.get(phoneId) ?? {
        ...heldUpright,
        ...(folds ? { hinge: 0 } : {}),
        ...startHeld,
      }
    )
  }
  const screenOf = (phoneId: string): SampleScreen => {
    const phone = listed.phones.find((each) => each.phoneId === phoneId)
    const { hinge = 0, orientation } = heldOf(phoneId)
    const isInside = hinge > 90
    const shape = phone?.model?.folds
      ? isInside
        ? "inside"
        : "outside"
      : phone && isTablet(phone)
        ? "tablet"
        : phone && hasHomeButton(phone)
          ? "button"
          : "phone"
    const turn = (degreesOf(orientation) + (isInside ? 90 : 0)) % 360
    return {
      ...(screens.get(phoneId) ?? newScreen),
      shape,
      turn,
      isDark: lookOf(phoneId).appearance === "dark",
    }
  }
  const show = async (phoneId: string) => {
    const held = { ...heldOf(phoneId), turn: screenOf(phoneId).turn }
    const watching = () =>
      [...readers].flatMap(([reader, watched]) => (watched === phoneId ? [reader] : []))
    for (const reader of watching()) await reader.draw({ kind: "held", held })
    const bytes = await samplePicture(screenOf(phoneId))
    if (!bytes) return
    for (const reader of watching()) await reader.draw({ kind: "still", bytes })
  }
  const without = (...keys: readonly ("missing" | "install")[]) => {
    const rest = { ...listed }
    for (const key of keys) delete rest[key]
    listed = rest
  }
  const goOn = (part: InstallPart, percent: number) => {
    if (listed.install?.part !== part || listed.install.failed !== undefined) return
    if (percent >= 100) return without("missing", "install")
    listed = { ...listed, install: { part, percent } }
    after(200, () => goOn(part, percent + 5))
  }
  return {
    limits: simulatorBounds,
    newTouchId: () => `touch-${++touches}`,
    list: async () => ({ ok: true, value: listed }),
    start: (phoneId) => {
      turn(phoneId, "starting")
      return new Promise((resolve) =>
        after(startMs, () => {
          turn(phoneId, "on")
          resolve({ ok: true, value: undefined })
        }),
      )
    },
    stop: (phoneId) => {
      turn(phoneId, "off")
      screens.delete(phoneId)
      for (const [reader, watched] of readers)
        if (watched === phoneId) reader.ended("lost")
      return done()
    },
    repair: () =>
      touch === "off"
        ? new Promise((resolve) =>
            after(startMs, () => {
              touch = "on"
              resolve({ ok: true, value: undefined })
            }),
          )
        : done(),
    install: (part) => {
      listed = { ...listed, install: { part } }
      after(200, () => goOn(part, 0))
      return done()
    },
    cancelInstall: () => {
      without("install")
      return done()
    },
    look: async (phoneId) => ({ ok: true, value: lookOf(phoneId) }),
    setLook: async (phoneId, look) => {
      looks.set(phoneId, { ...lookOf(phoneId), ...look })
      await show(phoneId)
      return done()
    },
    things: async (phoneId) => ({
      ok: true,
      value: { items: sampleThings(screenOf(phoneId)), complete: true },
    }),
    input: async (phoneId, input) => {
      if (input.kind === "fold")
        helds.set(phoneId, { ...heldOf(phoneId), hinge: input.degrees })
      if (input.kind === "turn")
        helds.set(phoneId, { ...heldOf(phoneId), orientation: input.to })
      const isMoved = input.kind === "fold" || input.kind === "turn"
      if (touch !== "on" && !isMoved) {
        touch = "off"
        return { ok: false, why: "touchOff" }
      }
      screens.set(phoneId, screenAfter(screenOf(phoneId), input))
      await show(phoneId)
      return done()
    },
    watch: (phoneId, reader) => {
      readers.set(reader, phoneId)
      void show(phoneId)
      return {
        close: () => {
          readers.delete(reader)
        },
      }
    },
  }
}
