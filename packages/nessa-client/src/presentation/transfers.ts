import type { RpcRequester } from "../application/session-port.js"
import {
  bounds,
  type AppTransfer,
  type AppsTransferReadResult,
} from "../generated/product.js"

export async function readTransfer(
  session: RpcRequester,
  transfer: AppTransfer,
  method: string,
): Promise<Uint8Array<ArrayBuffer>> {
  const bytes = new Uint8Array(transfer.size)
  let offset = 0
  while (offset < transfer.size) {
    const answer = (await session.request(method, {
      transferId: transfer.transferId,
      offset,
      maxBytes: Math.min(bounds.maxAppTransferPartBytes, transfer.size - offset),
    })) as AppsTransferReadResult
    if (answer.offset !== offset) throw new Error("Invalid transfer response")
    const part = fromBase64(answer.data)
    if (part.length === 0 || offset + part.length > transfer.size)
      throw new Error("Invalid transfer response")
    bytes.set(part, offset)
    offset += part.length
  }
  if ((await sha256(bytes)) !== transfer.digest)
    throw new Error("Invalid transfer response")
  return bytes
}

export async function sha256(bytes: Uint8Array<ArrayBuffer>): Promise<string> {
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes))
  return Array.from(digest, (byte) => byte.toString(16).padStart(2, "0")).join("")
}

export function fromBase64(text: string): Uint8Array<ArrayBuffer> {
  let binary: string
  try {
    binary = atob(text)
  } catch {
    throw new Error("Invalid base64")
  }
  return Uint8Array.from(binary, (char) => char.charCodeAt(0))
}

export function toBase64(bytes: Uint8Array): string {
  let binary = ""
  for (let index = 0; index < bytes.length; index += 0x8000)
    binary += String.fromCharCode(...bytes.subarray(index, index + 0x8000))
  return btoa(binary)
}

export function joinBytes(parts: readonly Uint8Array[]): Uint8Array<ArrayBuffer> {
  const whole = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0))
  let at = 0
  for (const part of parts) {
    whole.set(part, at)
    at += part.length
  }
  return whole
}
