export const DEVICE_KEY_BYTES = 32

export const INVITATION_BYTES = 16

export const ED25519_SPKI_PREFIX = Uint8Array.from([
  0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
])

export function bytesToHex(bytes: readonly number[]): string {
  return [...bytes].map((byte) => byte.toString(16).padStart(2, "0")).join("")
}

export function hexToBytes(hex: string): number[] | undefined {
  if (hex.length % 2 !== 0 || !/^[0-9a-f]+$/i.test(hex)) return undefined
  const bytes: number[] = []
  for (let at = 0; at < hex.length; at += 2)
    bytes.push(Number.parseInt(hex.slice(at, at + 2), 16))
  return bytes
}

export async function deviceKeyFingerprint(key: Uint8Array): Promise<string> {
  if (key.length !== DEVICE_KEY_BYTES) throw new Error("device key is not 32 bytes")
  const spki = new Uint8Array(ED25519_SPKI_PREFIX.length + key.length)
  spki.set(ED25519_SPKI_PREFIX, 0)
  spki.set(key, ED25519_SPKI_PREFIX.length)
  const digest = await crypto.subtle.digest("SHA-256", spki)
  return bytesToHex([...new Uint8Array(digest)])
}

const SHORT_FINGERPRINT_CHARS = 16

export function shortFingerprint(full: string): string {
  return (
    full
      .slice(0, SHORT_FINGERPRINT_CHARS)
      .toUpperCase()
      .match(/.{1,4}/g)
      ?.join(" ") ?? ""
  )
}
