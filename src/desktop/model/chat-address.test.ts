import { describe, expect, it } from "vitest"
import samples from "../../../protocol/product/samples/chat-address.json"
import { chatAddress, chatAt, isOwnAddress, placeAt } from "./chat-address"

describe("a chat's address", () => {
  it.each(samples)("reads and writes $address as the server does", (sample) => {
    const turn =
      sample.turnId === undefined
        ? undefined
        : { turnId: sample.turnId, reply: sample.reply === true }
    expect(placeAt(sample.address)).toEqual(
      turn ? { chatId: sample.sessionId, turn } : { chatId: sample.sessionId },
    )
    expect(chatAddress(sample.sessionId, turn)).toBe(sample.address)
    expect(isOwnAddress(sample.address)).toBe(true)
  })

  it.each([
    "nessa:session/",
    "nessa:session/../etc",
    "nessa://session/a/b",
    "nessa://session/a?send=1",
    "nessa://session/a#b",
    "nessa://settings/a",
    "nessa://session/a/turn/",
    "nessa://session/a/turn/b/c",
    "nessa://session/a/turn/b/reply/",
    "nessa://session/a/turn/%zz",
    "nessa://session/a/turn/b?approve=1",
    `nessa://session/a/turn/${"b".repeat(769)}`,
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
