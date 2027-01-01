import { describe, expect, it } from "vitest"
import { companionLabel, companionNamed, opensFrom, type Companion } from "./companion"

const phone: Companion = { appId: "phones", view: "phone", title: "iPhone 17e" }

describe("what stands beside a chat", () => {
  it("tells two owners' views of one id apart", () => {
    const own: Companion = { appId: null, view: "phone", title: "Own" }
    expect(companionNamed([phone, own], { appId: null, view: "phone" })).toBe(own)
    expect(companionNamed([phone], { appId: null, view: "phone" })).toBeUndefined()
    expect(companionNamed(undefined, phone)).toBeUndefined()
  })

  it("is named by its title, and its status when it has one", () => {
    expect(companionLabel(phone)).toBe("iPhone 17e")
    expect(companionLabel({ ...phone, status: "Running" })).toBe("iPhone 17e, Running")
  })

  it("[SERVICES-010|test|not-in-simple] opens services of a chat on any gateway unless they are off, and other views only here", () => {
    const services: Companion = { appId: null, view: "services", title: "Services" }
    const all = [phone, services]
    expect(opensFrom(all, { services: true, isHere: true })).toEqual(all)
    expect(opensFrom(all, { services: true, isHere: false })).toEqual([services])
    expect(opensFrom(all, { services: false, isHere: true })).toEqual([phone])
  })
})
