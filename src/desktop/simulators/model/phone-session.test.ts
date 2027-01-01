import { expect, it } from "vitest"
import {
  newPhoneSession,
  nextStep,
  onButUnready,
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
  expect(nextStep(ready, undefined)).toEqual({
    do: "start",
    phoneId: "17",
    isAlreadyOn: false,
  })
  expect(phonesShown(ready, undefined)).toMatchObject({ power: "starting" })
  expect(nextStep(phoneSession(ready, { type: "started" }), undefined)).toBeUndefined()
})

it("[SIMVIEW-004|test|another-came-on] starts the phone that was pressed, whatever comes on meanwhile", () => {
  const other: Phone = { ...phone, phoneId: "16", power: "on" }
  const pressed = after(listed({ missing: "helper" }), { type: "start", phoneId: "17" })
  const ready = phoneSession(pressed, listed({ phones: [other, phone] }))
  expect(nextStep(ready, "16")).toEqual({
    do: "start",
    phoneId: "17",
    isAlreadyOn: false,
  })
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
  expect(onButUnready(session, undefined)).toBe("17")
  expect(phonesShown(session, undefined)).toMatchObject({ power: "starting" })
  const begun = phoneSession(session, { type: "ready", phoneId: "17" })
  expect(onButUnready(begun, undefined)).toBeUndefined()
  expect(nextStep(begun, undefined)).toEqual({ do: "install", part: "helper" })
  const turnedOff = phoneSession(begun, listed())
  expect(nextStep(turnedOff, undefined)).toBeUndefined()
  expect(phonesShown(turnedOff, undefined)).toMatchObject({ power: "off" })
  const trouble = { words: "No network" }
  const failed = phoneSession(begun, { type: "notStarted", trouble })
  expect(onButUnready(failed, undefined)).toBeUndefined()
  expect(phonesShown(failed, undefined)).toMatchObject({ power: "off" })
  const off = after(listed({ missing: "helper" }))
  expect(onButUnready(off, undefined)).toBeUndefined()
  const stopping = phoneSession(session, { type: "stop", phoneId: "17" })
  expect(onButUnready(stopping, undefined)).toBeUndefined()
  expect(phonesShown(stopping, undefined)).toMatchObject({ power: "stopping" })
})

const ready = after(
  listed({ phones: [isOn] }),
  { type: "ready", phoneId: "17" },
  { type: "started" },
)
const touchOff: PhoneEvent = {
  type: "troubled",
  phoneId: "17",
  trouble: { words: "Off", isTouchOff: true },
}
const again: readonly PhoneEvent[] = [
  { type: "ready", phoneId: "17" },
  { type: "started" },
]

it("[SIMVIEW-024|test|checked-first] shows no phone that is on before it was checked, each time it comes on", () => {
  const seen = after(listed({ phones: [isOn] }))
  expect(onButUnready(seen, undefined)).toBe("17")
  expect(phonesShown(seen, undefined)).toMatchObject({
    power: "starting",
    isAlreadyOn: true,
  })
  const checking = phoneSession(seen, { type: "ready", phoneId: "17" })
  expect(nextStep(checking, undefined)).toEqual({
    do: "start",
    phoneId: "17",
    isAlreadyOn: true,
  })
  expect(phonesShown(ready, undefined)).toMatchObject({ power: "on" })
  expect(onButUnready(ready, undefined)).toBeUndefined()
  const back = [listed(), listed({ phones: [isOn] })].reduce(phoneSession, ready)
  expect(onButUnready(back, undefined)).toBe("17")
})

it("[SIMVIEW-024|test|checked-first] says that it starts until it came on, and then that it gets ready", () => {
  const starting = after(listed(), { type: "start", phoneId: "17" })
  expect(phonesShown(starting, undefined)).not.toHaveProperty("isAlreadyOn")
  const cameOn = [{ type: "cameOn" } as const, listed({ phones: [isOn] })].reduce(
    phoneSession,
    starting,
  )
  expect(phonesShown(cameOn, undefined)).toMatchObject({
    power: "starting",
    isAlreadyOn: true,
  })
})

it("[SIMVIEW-013|test|by-itself] gets a phone ready again when touch is switched off, and says what it does", () => {
  const lost = phoneSession(ready, touchOff)
  expect(lost.trouble).toBeUndefined()
  expect(onButUnready(lost, undefined)).toBe("17")
  expect(phonesShown(lost, undefined)).toMatchObject({
    power: "starting",
    isTouchLost: true,
  })
  const back = again.reduce(phoneSession, lost)
  expect(phonesShown(back, undefined)).toEqual({
    kind: "phone",
    phone: isOn,
    power: "on",
  })
})

it("[SIMVIEW-013|test|gives-up] stops after the third time without a touch that worked, and begins anew after one or a press of Start", () => {
  const twice = [touchOff, ...again, touchOff, ...again].reduce(phoneSession, ready)
  const thrice = phoneSession(twice, touchOff)
  expect(thrice.trouble).toMatchObject({ words: "Off" })
  expect(onButUnready(thrice, undefined)).toBeUndefined()
  expect(phonesShown(thrice, undefined)).toMatchObject({ power: "off" })
  expect(onButUnready([...again, touchOff].reduce(phoneSession, thrice), undefined)).toBe(
    "17",
  )
  const pressed = phoneSession(twice, { type: "worked", isTouchOn: false })
  expect(phoneSession(pressed, touchOff).trouble).toBeDefined()
  const touched = phoneSession(twice, { type: "worked", isTouchOn: true })
  expect(phoneSession(touched, touchOff).trouble).toBeUndefined()
})

it("[SIMVIEW-013|test|gives-up] keeps what one phone refused off another that takes its place", () => {
  const trouble = { words: "Off" }
  const off = phoneSession(ready, { type: "troubled", trouble, phoneId: "17" })
  expect(phoneSession(off, { type: "beside", phoneId: "17" }).trouble).toMatchObject(
    trouble,
  )
  expect(phoneSession(off, { type: "beside", phoneId: "16" }).trouble).toBeUndefined()
})

const isOther: Phone = { ...isOn, phoneId: "16", name: "iPhone 16" }
const both = listed({ phones: [isOn, isOther] })

it("[SIMVIEW-005|test|chat-first] leaves a check nobody pressed when another phone is put beside the chat", () => {
  const checking = after(both, { type: "ready", phoneId: "17" })
  const taken = phoneSession(checking, { type: "beside", phoneId: "16" })
  expect(onButUnready(taken, "16")).toBe("16")
  const late = phoneSession(taken, { type: "started" })
  expect(phonesShown(late, "16")).toMatchObject({ phone: isOther })
  const pressed = after(both, { type: "start", phoneId: "17" })
  const kept = phoneSession(pressed, { type: "beside", phoneId: "16" })
  expect(phonesShown(kept, "16")).toMatchObject({ phone: isOn })
  const own = phoneSession(checking, { type: "beside", phoneId: "17" })
  expect(onButUnready(own, "17")).toBeUndefined()
})

it("[SIMVIEW-024|test|checked-first] checks a phone that comes on again, whatever went wrong before", () => {
  const trouble = { words: "No" }
  const refused = [
    listed(),
    { type: "troubled", phoneId: "17", trouble } as const,
    listed({ phones: [isOn] }),
  ].reduce(phoneSession, ready)
  expect(onButUnready(refused, undefined)).toBe("17")
  const late = [
    { type: "ready", phoneId: "17" } as const,
    listed(),
    { type: "notStarted", trouble } as const,
  ].reduce(phoneSession, after(listed({ phones: [isOn] })))
  expect(late.trouble).toBeUndefined()
  const other = after(
    listed({ phones: [phone, isOther] }),
    { type: "start", phoneId: "17" },
    { type: "notStarted", trouble },
    { type: "beside", phoneId: "16" },
  )
  expect(onButUnready(other, "16")).toBe("16")
})

it("[SIMVIEW-004|test|already-on] gets the helper again when it goes missing later", () => {
  const gone = phoneSession(ready, listed({ phones: [isOn], missing: "helper" }))
  expect(onButUnready(gone, undefined)).toBe("17")
})

it("[SIMVIEW-013|test|gives-up] counts each phone's losses by itself", () => {
  const twice = [touchOff, ...again, touchOff].reduce(
    phoneSession,
    phoneSession(ready, both),
  )
  const other = phoneSession(twice, { type: "beside", phoneId: "16" })
  expect(phonesShown(other, "16")).not.toHaveProperty("isTouchLost")
  const lost = phoneSession(other, { ...touchOff, phoneId: "16" })
  expect(lost.trouble).toBeUndefined()
})
