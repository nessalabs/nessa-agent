import { expect, it } from "vitest"
import {
  newPhoneSession,
  nextStep,
  phoneSession,
  phonesShown,
  type PhoneEvent,
  type PhoneSession,
} from "./phone-session"
import type { Phone, PhonesListed } from "./phones"

const phone: Phone = {
  phoneId: "17",
  name: "iPhone 17",
  system: "iOS 27.0",
  power: "off",
}
const listed = (rest: Partial<PhonesListed> = {}): PhoneEvent => ({
  type: "listed",
  listed: { phones: [phone], ...rest },
})
const after = (...events: readonly PhoneEvent[]): PhoneSession =>
  events.reduce(phoneSession, newPhoneSession)

it("[SIMVIEW-004|test|installs-first] installs what is missing once each, then starts", () => {
  const phoneMissing = listed({ phones: [], missing: "phone" })
  const begun = after(phoneMissing, { type: "start" })
  expect(nextStep(begun, undefined)).toEqual({ do: "install", part: "phone" })
  const installing = phoneSession(begun, { type: "began", part: "phone" })
  expect(nextStep(installing, undefined)).toBeUndefined()
  const helperMissing = phoneSession(installing, listed({ missing: "helper" }))
  expect(nextStep(helperMissing, undefined)).toEqual({ do: "install", part: "helper" })
  const running = listed({ missing: "helper", install: { part: "helper", percent: 4 } })
  expect(nextStep(phoneSession(helperMissing, running), undefined)).toBeUndefined()
  const ready = phoneSession(helperMissing, listed())
  expect(nextStep(ready, undefined)).toEqual({ do: "start", phoneId: "17" })
  expect(phonesShown(ready, undefined)).toMatchObject({ power: "starting" })
  expect(nextStep(phoneSession(ready, { type: "started" }), undefined)).toBeUndefined()
})

it("[SIMVIEW-004|test|start-failed] forgets the start when an install it began failed, not for an older failure", () => {
  const install = { part: "helper", failed: "No network" } as const
  const old = after(listed({ missing: "helper", install }), { type: "start" })
  expect(nextStep(old, undefined)).toEqual({ do: "install", part: "helper" })
  const again = phoneSession(old, { type: "began", part: "helper" })
  const failed = phoneSession(again, listed({ missing: "helper", install }))
  expect(failed).toMatchObject({ trouble: "No network" })
  expect(nextStep(failed, undefined)).toBeUndefined()
  expect(phonesShown(failed, undefined)).toMatchObject({ kind: "phone", power: "off" })
})

it("[SIMVIEW-002|test|each-missing-part] forgets the start when something Nessa can't get turns out to be missing", () => {
  const stuck = phoneSession(
    after(listed(), { type: "start" }),
    listed({ missing: "node" }),
  )
  expect(phonesShown(stuck, undefined)).toEqual({ kind: "setup", missing: "node" })
  expect(nextStep(phoneSession(stuck, listed()), undefined)).toBeUndefined()
})

it("[SIMVIEW-005|test|picked] keeps the picked phone until another stands beside the chat", () => {
  const other: Phone = { ...phone, phoneId: "16", name: "iPhone 16" }
  const both = listed({ phones: [phone, other] })
  const picked = after(both, { type: "picked", phoneId: "16" })
  expect(phonesShown(picked, "17")).toMatchObject({ phone: other })
  const placed = phoneSession(picked, { type: "beside" })
  expect(phonesShown(placed, "17")).toMatchObject({ phone })
})

it("[SIMVIEW-002|test|goes-on-by-itself] keeps the last list through one lost answer and says so only when there never was one", () => {
  const lost: PhoneEvent = { type: "refused", why: "unanswered" }
  expect(phonesShown(after(lost), undefined)).toEqual({
    kind: "refused",
    why: "unanswered",
  })
  expect(phonesShown(after(listed(), lost), undefined)).toMatchObject({ kind: "phone" })
  expect(
    phonesShown(after(listed(), { type: "refused", why: "denied" }), undefined),
  ).toEqual({ kind: "refused", why: "denied" })
  expect(phonesShown(after(lost, listed()), undefined)).toMatchObject({ kind: "phone" })
})
