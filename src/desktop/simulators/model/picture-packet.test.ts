import { expect, it } from "vitest"
import { codecOf, picturePacket } from "./picture-packet"

it("[SIMVIEW-006|test|drawn] reads a packet's kind from its first byte and passes over the unknown", () => {
  expect(picturePacket(Uint8Array.of(4, 9, 8))).toEqual({
    kind: "still",
    bytes: Uint8Array.of(9, 8),
  })
  expect(picturePacket(Uint8Array.of(9, 1))).toBeUndefined()
  expect(picturePacket(new Uint8Array())).toBeUndefined()
})

it("[SIMVIEW-015|test|as-held] reads a packet that says how the phone is held", () => {
  const packet = (told: string) =>
    picturePacket(Uint8Array.of(5, ...new TextEncoder().encode(told)))
  const held = { turn: 270, orientation: "landscape_right" }
  expect(packet(JSON.stringify(held))).toEqual({ kind: "held", held })
  expect(packet("{")).toBeUndefined()
})

it("[SIMVIEW-006|test|drawn] names the codec from how the picture is described", () => {
  expect(codecOf(Uint8Array.of(1, 0x64, 0, 0x2a, 0xff))).toBe("avc1.64002a")
  expect(codecOf(Uint8Array.of(2, 0x64, 0, 0x2a))).toBeUndefined()
  expect(codecOf(Uint8Array.of(1, 0x64))).toBeUndefined()
})
