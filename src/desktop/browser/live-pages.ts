import { previewPane, type PopupWindow } from "../../host/window"
import type { PermissionAsk } from "./browser-everyday"
import {
  noHandover,
  stepHandover,
  type Handover,
  type HandoverEvent,
} from "./model/page-handover"

export interface LivePage {
  readonly key: string
  readonly url: string
  readonly title: string | null
  readonly favicon: string | null
  readonly audible: boolean
  readonly permission: PermissionAsk | null
  readonly popups: readonly PopupWindow[]
}

export const handoverMs = 2_000

let handover: Handover<LivePage> = noHandover

export async function closePage(key: string): Promise<void> {
  try {
    await previewPane(key, { kind: "close" })
  } catch (cause) {
    console.warn("Browser view close failed; hiding before retry", key, cause)
    try {
      await previewPane(key, { kind: "place", bounds: null })
    } catch (hideError) {
      console.warn("Browser view could not be hidden", key, hideError)
    }
    try {
      await previewPane(key, { kind: "close" })
    } catch (closeError) {
      console.error("Browser view cleanup failed", key, closeError)
    }
  }
}

function step(event: HandoverEvent<LivePage>): LivePage | null {
  const { next, close, give } = stepHandover(handover, event)
  handover = next
  if (close) void closePage(close.key)
  return give
}

export function offerPage(to: string, from: string): void {
  step({ kind: "offered", to, from })
}

export function withdrawPage(from: string): void {
  step({ kind: "withdrawn", from })
}

export function releasePage(from: string, page: LivePage): void {
  step({ kind: "released", from, page })
  setTimeout(() => step({ kind: "lapsed", page }), handoverMs)
}

export function claimPage(by: string): LivePage | null {
  return step({ kind: "claimed", by })
}
