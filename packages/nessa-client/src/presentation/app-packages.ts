import type { AppPackage, AppReview, AppsPackageResult } from "../generated/product.js"
import { fromBase64 } from "../application/base64.js"
import { checkedShape } from "../protocol/product-shape.js"
import { readTransfer, sendTransfer, type TransferCalls } from "./transfers.js"

export type CheckedAppPackage = {
  readonly package: AppPackage
  readonly review: AppReview
}

type Sending = Pick<TransferCalls, "beginTransfer" | "writeTransfer">

export function sendAppPackage(calls: Sending, pkg: AppPackage): Promise<string> {
  return sendTransfer(calls, new TextEncoder().encode(JSON.stringify(pkg)))
}

export function sendAppPage(calls: Sending, page: string): Promise<string> {
  return sendTransfer(calls, fromBase64(page))
}

export async function openAppPackage(
  calls: Pick<TransferCalls, "readTransfer">,
  { package: inline, transfer, review }: AppsPackageResult,
): Promise<CheckedAppPackage> {
  if (!transfer) return { package: inline as AppPackage, review }
  const bytes = await readTransfer(calls, transfer)
  let parsed: unknown
  try {
    parsed = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes))
  } catch {
    throw new Error("Invalid app package response")
  }
  return {
    package: checkedShape("apps.transferRead", parsed, "AppPackage") as AppPackage,
    review,
  }
}
