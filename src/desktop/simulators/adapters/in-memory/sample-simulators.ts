import { simulatorBounds } from "@nessa/client/internal"
import type { PictureReader, SimulatorsSource } from "../../application/ports"
import type { PhoneInput } from "../../model/phone-inputs"
import {
  hasHomeButton,
  isTablet,
  type InstallPart,
  type Phone,
  type PhonesListed,
} from "../../model/phones"
import { samplePicture, type SampleScreen } from "./sample-picture"

export const samplePhones: readonly Phone[] = [
  { phoneId: "17", name: "iPhone 17", system: "iOS 27.0", power: "off" },
  { phoneId: "17-pro", name: "iPhone 17 Pro", system: "iOS 27.0", power: "off" },
  { phoneId: "17-max", name: "iPhone 17 Pro Max", system: "iOS 27.0", power: "off" },
  { phoneId: "pad", name: "iPad Pro 11-inch", system: "iOS 27.0", power: "off" },
]

const newScreen: Omit<SampleScreen, "shape"> = { typed: "", locked: false }

function screenAfter(screen: SampleScreen, input: PhoneInput): SampleScreen {
  switch (input.kind) {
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
          return { shape: screen.shape, ...newScreen }
      }
  }
}

export interface SampleMac extends Partial<PhonesListed> {
  readonly isTouchOff?: boolean
}

const oneOn = samplePhones.map((phone) =>
  phone.phoneId === "17" ? { ...phone, power: "on" as const } : phone,
)

const macs: Readonly<Record<string, SampleMac>> = {
  "touch-off": { isTouchOff: true },
  "no-helper": { phones: oneOn, missing: "helper" },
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
}: {
  after: (ms: number, run: () => void) => unknown
  mac?: SampleMac
  startMs?: number
}): SimulatorsSource {
  const { isTouchOff: startsOff = false, ...told } = mac
  let isTouchOff = startsOff
  let listed: PhonesListed = { phones: samplePhones, ...told }
  const screens = new Map<string, SampleScreen>()
  const readers = new Map<PictureReader, string>()
  let touches = 0
  const done = async () => ({ ok: true, value: undefined }) as const
  const turn = (phoneId: string, power: Phone["power"]) => {
    const phones = listed.phones.map((phone) =>
      phone.phoneId === phoneId ? { ...phone, power } : phone,
    )
    listed = { ...listed, phones }
  }
  const screenOf = (phoneId: string): SampleScreen => {
    const phone = listed.phones.find((each) => each.phoneId === phoneId)
    const shape =
      phone && isTablet(phone)
        ? "tablet"
        : phone && hasHomeButton(phone)
          ? "button"
          : "phone"
    return screens.get(phoneId) ?? { shape, ...newScreen }
  }
  const show = async (phoneId: string) => {
    const bytes = await samplePicture(screenOf(phoneId))
    if (!bytes) return
    for (const [reader, watched] of readers)
      if (watched === phoneId) await reader.draw({ kind: "still", bytes })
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
      new Promise((resolve) =>
        after(startMs, () => {
          isTouchOff = false
          resolve({ ok: true, value: undefined })
        }),
      ),
    install: (part) => {
      listed = { ...listed, install: { part } }
      after(200, () => goOn(part, 0))
      return done()
    },
    cancelInstall: () => {
      without("install")
      return done()
    },
    input: async (phoneId, input) => {
      if (isTouchOff) return { ok: false, why: "touchOff" }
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
