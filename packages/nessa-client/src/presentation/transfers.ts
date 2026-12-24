import { sha256Hex } from "../application/sha256-hex.js"
import { fromBase64, toBase64 } from "../application/base64.js"
import {
  bounds,
  type AppTransfer,
  type AppsTransferBeginParams,
  type AppsTransferBeginResult,
  type AppsTransferReadParams,
  type AppsTransferReadResult,
  type AppsTransferWriteParams,
  type AppsTransferWriteResult,
} from "../generated/product.js"

export interface TransferCalls {
  beginTransfer(params: AppsTransferBeginParams): Promise<AppsTransferBeginResult>
  writeTransfer(params: AppsTransferWriteParams): Promise<AppsTransferWriteResult>
  readTransfer(params: AppsTransferReadParams): Promise<AppsTransferReadResult>
}

export async function sendTransfer(
  calls: Pick<TransferCalls, "beginTransfer" | "writeTransfer">,
  bytes: Uint8Array<ArrayBuffer>,
): Promise<string> {
  const { transferId } = await calls.beginTransfer({
    size: bytes.length,
    digest: await sha256Hex(bytes),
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
  if ((await sha256Hex(bytes)) !== transfer.digest)
    throw new Error("Invalid transfer response")
  return bytes
}
