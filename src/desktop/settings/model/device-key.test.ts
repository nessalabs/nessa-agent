import { describe, expect, it } from "vitest"
import vectors from "../../../../protocol/fixtures/nessa-cloud-devices-vectors.json"
import { deviceKeyFingerprint, hexToBytes, shortFingerprint } from "./device-key"

describe("deviceKeyFingerprint", () => {
  it("is SHA-256 of the Ed25519 SubjectPublicKeyInfo, not the raw key", async () => {
    const key = new Uint8Array(32).fill(1)
    await expect(deviceKeyFingerprint(key)).resolves.toBe(
      "182ff9da701fd144e2fd2cd41da8ddba979eb01b2bf7fcc3376f4b1b2ecee4e7",
    )
  })

  it("refuses a key that is not 32 bytes", async () => {
    await expect(deviceKeyFingerprint(new Uint8Array(31))).rejects.toThrow(/32/)
  })
})

describe("shortFingerprint", () => {
  it("[NINTRO-005|test|short-fingerprint-vector] is the first 16 hex characters, upper case, in four groups, as the frozen vector says", async () => {
    const key = Uint8Array.from(hexToBytes(vectors.publicKeys.phoneDeviceKey) ?? [])
    const full = await deviceKeyFingerprint(key)
    expect(full).toBe(vectors.fingerprint.phoneDeviceFingerprint)
    expect(shortFingerprint(full)).toBe(vectors.fingerprint.phoneDeviceShortFingerprint)
    expect(shortFingerprint(full)).toBe("F98D 04C0 7851 5FD8")
  })
})
