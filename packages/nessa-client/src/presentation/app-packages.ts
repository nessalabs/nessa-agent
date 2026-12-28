import type {
  PluginPackage,
  PluginReview,
  PluginPackageResult,
} from "../generated/product.js"
import { fromBase64 } from "../application/base64.js"
import { checkedShape } from "../protocol/product-shape.js"
import { readTransfer, sendTransfer, type TransferCalls } from "./transfers.js"

export type CheckedAppPackage = {
  readonly package: PluginPackage
  readonly review: PluginReview
}

type Sending = Pick<TransferCalls, "beginTransfer" | "writeTransfer">

export function sendAppPackage(calls: Sending, pkg: PluginPackage): Promise<string> {
  return sendTransfer(calls, new TextEncoder().encode(JSON.stringify(pkg)))
}

export function sendAppPage(calls: Sending, page: string): Promise<string> {
  return sendTransfer(calls, fromBase64(page))
}

export async function openAppPackage(
  calls: Pick<TransferCalls, "readTransfer">,
  { package: inline, transfer, review }: PluginPackageResult,
): Promise<CheckedAppPackage> {
  if (!transfer) return { package: inline as PluginPackage, review }
  const bytes = await readTransfer(calls, transfer)
  let parsed: unknown
  try {
    parsed = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes))
  } catch {
    throw new Error("Invalid app package response")
  }
  return {
    package: checkedShape(
      "plugins.readTransfer",
      parsed,
      "PluginPackage",
    ) as PluginPackage,
    review,
  }
}
