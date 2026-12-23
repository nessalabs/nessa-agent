import type { RpcRequester } from "../ports/session-port.js"
import {
  bounds,
  ProductMethod,
  type AppTransfer,
  type AppsTransferBeginParams,
  type AppsTransferBeginResult,
  type AppsTransferReadParams,
  type AppsTransferReadResult,
  type AppsTransferWriteParams,
  type AppsTransferWriteResult,
} from "../generated/product.js"

export const docPieceBytes = 32 * 1024

export interface TransferCalls {
  beginTransfer(params: AppsTransferBeginParams): Promise<AppsTransferBeginResult>
  writeTransfer(params: AppsTransferWriteParams): Promise<AppsTransferWriteResult>
  readTransfer(params: AppsTransferReadParams): Promise<AppsTransferReadResult>
}

export function transferCalls(session: RpcRequester): TransferCalls {
  return {
    beginTransfer: async (params) =>
      (await session.request(
        ProductMethod.AppsTransferBegin,
        params,
      )) as AppsTransferBeginResult,
    writeTransfer: async (params) =>
      (await session.request(
        ProductMethod.AppsTransferWrite,
        params,
      )) as AppsTransferWriteResult,
    readTransfer: async (params) =>
      (await session.request(
        ProductMethod.AppsTransferRead,
        params,
      )) as AppsTransferReadResult,
  }
}

export async function sendTransfer(
  calls: Pick<TransferCalls, "beginTransfer" | "writeTransfer">,
  bytes: Uint8Array<ArrayBuffer>,
): Promise<string> {
  const { transferId } = await calls.beginTransfer({
    size: bytes.length,
    digest: await sha256(bytes),
  })
  let offset = 0
  do {
    const part = bytes.subarray(offset, offset + bounds.maxAppTransferPartBytes)
    const last = offset + part.length === bytes.length
    await calls.writeTransfer({ transferId, offset, data: toBase64(part), last })
    offset += part.length
  } while (offset < bytes.length)
  return transferId
}

export async function readTransfer(
  calls: Pick<TransferCalls, "readTransfer">,
  transfer: AppTransfer,
): Promise<Uint8Array<ArrayBuffer>> {
  const bytes = new Uint8Array(transfer.size)
  let offset = 0
  while (offset < transfer.size) {
    const answer = await calls.readTransfer({
      transferId: transfer.transferId,
      offset,
      maxBytes: Math.min(bounds.maxAppTransferPartBytes, transfer.size - offset),
    })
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
