import type { WindowKey } from "../ports/visitor-dial.js"

const hex = (bytes: ArrayBuffer): string =>
  [...new Uint8Array(bytes)].map((byte) => byte.toString(16).padStart(2, "0")).join("")

export async function newWindowKey(): Promise<WindowKey> {
  const { subtle } = globalThis.crypto
  const pair = (await subtle.generateKey("Ed25519", false, [
    "sign",
    "verify",
  ])) as CryptoKeyPair
  return {
    publicKey: hex(await subtle.exportKey("raw", pair.publicKey)),
    sign: async (bytes) =>
      hex(await subtle.sign("Ed25519", pair.privateKey, Uint8Array.from(bytes))),
  }
}
