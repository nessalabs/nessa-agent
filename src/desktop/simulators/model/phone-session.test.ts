import { expect, it } from "vitest"
import {
  newPhoneSession,
  nextStep,
  onWithoutHelper,
  phoneSession,
  phonesShown,
  standsBeside,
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

it("[SIMVIEW-004|test|another-came-on] starts the phone that was pressed, whatever comes on meanwhile", () => {
  const other: Phone = { ...phone, phoneId: "16", power: "on" }
  const pressed = after(listed({ missing: "helper" }), { type: "start", phoneId: "17" })
  const ready = phoneSession(pressed, listed({ phones: [other, phone] }))
  expect(nextStep(ready, "16")).toEqual({ do: "start", phoneId: "17" })
  expect(phonesShown(ready, "16")).toMatchObject({ phone })
  const started = phoneSession(ready, { type: "started" })
  expect(phonesShown(started, "16")).toMatchObject({ phone })
})

it("[SIMVIEW-004|test|start-failed] forgets the start when an install it began failed or is gone, not for an older failure", () => {
  const install = { part: "helper", failed: "No network" } as const
  const old = after(listed({ missing: "helper", install }), { type: "start" })
  expect(nextStep(old, undefined)).toEqual({ do: "install", part: "helper" })
  const asked = phoneSession(old, { type: "began", part: "helper" })
  const stillOld = phoneSession(asked, listed({ missing: "helper", install }))
  expect(phonesShown(stillOld, undefined)).toMatchObject({ power: "starting" })
  const again = phoneSession(stillOld, { type: "accepted" })
  const gone = phoneSession(again, listed({ missing: "helper" }))
  expect(gone.trouble).toEqual({ words: "The phone’s helper wasn’t installed" })
  expect(phonesShown(gone, undefined)).toMatchObject({ power: "off" })
  const failed = phoneSession(again, listed({ missing: "helper", install }))
  expect(failed.trouble).toMatchObject({ reason: "No network" })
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
  const placed = phoneSession(picked, { type: "beside", phoneId: "17" })
  expect(phonesShown(placed, "17")).toMatchObject({ phone })
  const gone = phoneSession(picked, { type: "beside" })
  expect(phonesShown(gone, undefined)).toMatchObject({ phone: other })
})

it("[SIMVIEW-005|test|placed-late] keeps a newer pick when a phone this screen placed arrives beside the chat", () => {
  const other: Phone = { ...phone, phoneId: "16", name: "iPhone 16" }
  const picked = after(
    listed({ phones: [phone, other] }),
    { type: "placing", phoneId: "18" },
    { type: "placing", phoneId: "17" },
    { type: "picked", phoneId: "16" },
  )
  expect(standsBeside(picked, undefined)).toBe("17")
  const placed = phoneSession(picked, { type: "beside", phoneId: "17" })
  expect(phonesShown(placed, "17")).toMatchObject({ phone: other })
  expect(standsBeside(placed, "17")).toBe("17")
  const byAnother = phoneSession(placed, { type: "beside", phoneId: "17" })
  expect(phonesShown(byAnother, "17")).toMatchObject({ phone })
})

it("[SIMVIEW-005|test|not-put] no longer counts a phone that wasn't placed, or was turned off, as beside the chat", () => {
  const placing = after({ type: "placing", phoneId: "17" })
  const trouble = { words: "No" }
  const failed = phoneSession(placing, { type: "notPlaced", phoneId: "17", trouble })
  expect(standsBeside(failed, "16")).toBe("16")
  const off = phoneSession(placing, { type: "stopped", phoneId: "17" })
  expect(standsBeside(off, undefined)).toBeUndefined()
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

const isOn: Phone = { ...phone, power: "on" }

it("[SIMVIEW-004|test|already-on] a phone that is on without its helper is made ready, never shown as if it worked", () => {
  const session = after(listed({ phones: [isOn], missing: "helper" }))
  expect(onWithoutHelper(session, undefined)).toBe("17")
  expect(phonesShown(session, undefined)).toMatchObject({ power: "starting" })
  const begun = phoneSession(session, {
    type: "start",
    phoneId: "17",
    isAlreadyOn: true,
  })
  expect(onWithoutHelper(begun, undefined)).toBeUndefined()
  expect(nextStep(begun, undefined)).toEqual({ do: "install", part: "helper" })
  const turnedOff = phoneSession(begun, listed())
  expect(nextStep(turnedOff, undefined)).toBeUndefined()
  expect(phonesShown(turnedOff, undefined)).toMatchObject({ power: "off" })
  const trouble = { words: "No network" }
  const failed = phoneSession(begun, { type: "notStarted", trouble })
  expect(onWithoutHelper(failed, undefined)).toBeUndefined()
  expect(phonesShown(failed, undefined)).toMatchObject({ power: "off" })
  const off = after(listed({ missing: "helper" }))
  expect(onWithoutHelper(off, undefined)).toBeUndefined()
  const stopping = phoneSession(session, { type: "stop", phoneId: "17" })
  expect(onWithoutHelper(stopping, undefined)).toBeUndefined()
  expect(phonesShown(stopping, undefined)).toMatchObject({ power: "stopping" })
})

it("[SIMVIEW-013|test|stays] says touch is off until a touch works or it is repaired", () => {
  const trouble = { words: "Off", isTouchOff: true }
  const off = after(listed({ phones: [isOn] }), { type: "troubled", trouble })
  expect(phoneSession(off, { type: "worked", isTouchOn: false }).touchOff).toEqual(
    trouble,
  )
  expect(phoneSession(off, { type: "worked", isTouchOn: true }).touchOff).toBeUndefined()
  const repairing = phoneSession(off, { type: "repair", phoneId: "17" })
  expect(repairing).toMatchObject({ repairing: "17" })
  expect(repairing.touchOff).toBeUndefined()
  const ended = phoneSession(repairing, { type: "repaired", phoneId: "17" })
  expect(ended.repairing).toBeUndefined()
  const lateAnswer = phoneSession(repairing, { type: "troubled", trouble })
  expect(
    phoneSession(lateAnswer, { type: "repaired", phoneId: "17" }).touchOff,
  ).toBeUndefined()
  const picked = phoneSession(repairing, { type: "picked", phoneId: "16" })
  const late: PhoneEvent = { type: "repaired", phoneId: "17", trouble }
  expect(phoneSession(picked, late).touchOff).toBeUndefined()
  const other = phoneSession(repairing, { type: "beside", phoneId: "16" })
  expect(phoneSession(other, late).touchOff).toBeUndefined()
  const same = phoneSession(repairing, { type: "beside", phoneId: "17" })
  const failed = { type: "repaired", phoneId: "17", trouble: { words: "No answer" } }
  expect(phoneSession(same, failed as PhoneEvent).touchOff).toEqual({
    words: "No answer",
    isTouchOff: true,
    phoneId: "17",
  })
})

it("[SIMVIEW-013|test|stays] keeps what one phone refused off another that takes its place", () => {
  const trouble = { words: "Off", isTouchOff: true }
  const off = after(listed({ phones: [isOn] }), {
    type: "troubled",
    trouble,
    phoneId: "17",
  })
  expect(phoneSession(off, { type: "beside", phoneId: "17" }).touchOff).toMatchObject(
    trouble,
  )
  expect(phoneSession(off, { type: "beside", phoneId: "16" }).touchOff).toBeUndefined()
})

it("[SIMVIEW-013|test|stays] keeps saying touch is off when something else goes wrong", () => {
  const touchOff = { words: "Off", isTouchOff: true, phoneId: "17" }
  const off = after(listed({ phones: [isOn] }), {
    type: "troubled",
    trouble: touchOff,
    phoneId: "17",
  })
  const tooLong = { words: "Too long" }
  const both = phoneSession(off, { type: "troubled", trouble: tooLong, phoneId: "17" })
  expect(both).toMatchObject({ touchOff, trouble: tooLong })
  const pressed = phoneSession(both, { type: "worked", isTouchOn: false })
  expect(pressed.trouble).toBeUndefined()
  expect(pressed.touchOff).toEqual(touchOff)
  const touched = phoneSession(both, { type: "worked", isTouchOn: true })
  expect(touched.trouble).toBeUndefined()
  expect(touched.touchOff).toBeUndefined()
})
