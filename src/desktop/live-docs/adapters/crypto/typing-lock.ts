import type { Lock, Place } from "@nessalabs/nessa-sync-web"

const NONCE_BYTES = 12
const nameOf = new TextEncoder().encode("nessa live typing: the public name of a key")

export async function typingLock(secret: Uint8Array): Promise<Lock> {
  const bytes = Uint8Array.from(secret)
  const [name, key] = await Promise.all([
    crypto.subtle.digest("SHA-256", Uint8Array.from([...nameOf, ...bytes])),
    crypto.subtle.importKey("raw", bytes, "AES-GCM", false, ["encrypt", "decrypt"]),
  ])
  return {
    key: hex(new Uint8Array(name)),
    async seal(plain, place, id) {
      const iv = crypto.getRandomValues(new Uint8Array(NONCE_BYTES))
      const cipher = { name: "AES-GCM", iv, additionalData: bound(place, id) }
      const sealed = await crypto.subtle.encrypt(cipher, key, Uint8Array.from(plain))
      const whole = new Uint8Array(NONCE_BYTES + sealed.byteLength)
      whole.set(iv)
      whole.set(new Uint8Array(sealed), NONCE_BYTES)
      return whole
    },
    async open(sealed, place, id) {
      const iv = Uint8Array.from(sealed.subarray(0, NONCE_BYTES))
      const cipher = { name: "AES-GCM", iv, additionalData: bound(place, id) }
      const rest = Uint8Array.from(sealed.subarray(NONCE_BYTES))
      try {
        return new Uint8Array(await crypto.subtle.decrypt(cipher, key, rest))
      } catch {
        return undefined
      }
    },
  }
}

function bound({ scope, stream }: Place, id: string): Uint8Array<ArrayBuffer> {
  return new TextEncoder().encode(JSON.stringify([scope, stream, id]))
}

function hex(bytes: Uint8Array): string {
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("")
}
