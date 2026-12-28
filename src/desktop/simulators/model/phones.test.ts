import { expect, it } from "vitest"
import { phoneShown, type Phone, type PhonePower } from "./phones"

const phone = (phoneId: string, name: string, power: PhonePower = "off"): Phone => ({
  phoneId,
  name,
  system: "iOS 27.0",
  power,
})

it("[SIMVIEW-005|test|which-one] shows the picked one, else the one beside the chat, else one that is on, else the newest iPhone", () => {
  const phones = [
    phone("pad", "iPad Pro"),
    phone("17", "iPhone 17"),
    phone("16", "iPhone 16", "on"),
    phone("15", "iPhone 15"),
  ]
  expect(phoneShown(phones, "15", "17")?.phoneId).toBe("15")
  expect(phoneShown(phones, undefined, "17")?.phoneId).toBe("17")
  expect(phoneShown(phones, "gone", "gone too")?.phoneId).toBe("16")
  expect(phoneShown(phones.slice(0, 2), undefined, undefined)?.phoneId).toBe("17")
  expect(phoneShown(phones.slice(0, 1), undefined, undefined)?.phoneId).toBe("pad")
  expect(phoneShown([], undefined, undefined)).toBeUndefined()
})
