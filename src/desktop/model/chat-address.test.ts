import { describe, expect, it } from "vitest"
import samples from "../../../protocol/product/samples/chat-address.json"
import { chatAt, isOwnAddress } from "./chat-address"

describe("a chat's address", () => {
  it.each(samples)("reads the address the server writes for $sessionId", (sample) => {
    expect(chatAt(sample.address)).toBe(sample.sessionId)
    expect(isOwnAddress(sample.address)).toBe(true)
  })

  it.each([
    "nessa:session/",
    "nessa:session/../etc",
    "nessa://session/a/b",
    "nessa://session/a?send=1",
    "nessa://session/a#b",
    "nessa://settings/a",
    " nessa://session/a",
    `nessa://session/${"a".repeat(129)}`,
  ])("names no chat in %j, and stays Nessa's own", (address) => {
    expect(chatAt(address)).toBeUndefined()
    expect(isOwnAddress(address)).toBe(true)
  })

  it.each([
    "https://nessa.example/session/a",
    "session/a",
    "nessa",
    "nessa-x://session/a",
  ])("leaves %j to whoever owns it", (address) => {
    expect(chatAt(address)).toBeUndefined()
    expect(isOwnAddress(address)).toBe(false)
  })
})
