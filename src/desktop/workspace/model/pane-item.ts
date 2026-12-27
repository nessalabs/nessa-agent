import { decodeId, encodeId } from "../../model/id-encoding"
import type { WidgetRef } from "../../widgets/model/widget-ref"
import { isTerminalId } from "./gateway-id"

export type PaneItem =
  | { readonly kind: "session"; readonly sessionId: string }
  | { readonly kind: "widget"; readonly widget: WidgetRef }
  | { readonly kind: "terminal"; readonly terminalId: string }
  | { readonly kind: "app"; readonly app: AppViewRef }
  | { readonly kind: "page"; readonly pageId: string }

export interface AppViewRef {
  readonly appId: string
  readonly view: string
}

declare const paneItemBrand: unique symbol
export type PaneItemKey = string & { readonly [paneItemBrand]: true }

const sessionPrefix = "s:"
const widgetPrefix = "w:"
const terminalPrefix = "t:"
const appPrefix = "a:"
const pagePrefix = "p:"

export function sessionItem(sessionId: string): PaneItem {
  return { kind: "session", sessionId }
}

export function widgetItem(widget: WidgetRef): PaneItem {
  return { kind: "widget", widget }
}

export function terminalItem(terminalId: string): PaneItem {
  return { kind: "terminal", terminalId }
}

export function appItem({ appId, view }: AppViewRef): PaneItem {
  return { kind: "app", app: { appId, view } }
}

export function pageItem(pageId: string): PaneItem {
  return { kind: "page", pageId }
}

export function paneItemKey(item: PaneItem): PaneItemKey {
  const key =
    item.kind === "session"
      ? `${sessionPrefix}${item.sessionId}`
      : item.kind === "terminal"
        ? `${terminalPrefix}${item.terminalId}`
        : item.kind === "app"
          ? `${appPrefix}${encodeId(item.app.appId)}:${encodeId(item.app.view)}`
          : item.kind === "page"
            ? `${pagePrefix}${encodeId(item.pageId)}`
            : `${widgetPrefix}${encodeId(item.widget.plugin)}:${encodeId(item.widget.id)}`
  return key as PaneItemKey
}

export const roomProbeKey = "?" as PaneItemKey

export function paneItemOf(key: string): PaneItem | null {
  if (key.startsWith(sessionPrefix)) return sessionItem(key.slice(sessionPrefix.length))
  if (key.startsWith(terminalPrefix)) {
    const id = key.slice(terminalPrefix.length)
    return isTerminalId(id) ? terminalItem(id) : null
  }
  if (key.startsWith(appPrefix)) {
    const named = decodedPair(key.slice(appPrefix.length))
    return named && appItem({ appId: named[0], view: named[1] })
  }
  if (key.startsWith(pagePrefix)) {
    const pageId = decodeId(key.slice(pagePrefix.length))
    return pageId ? pageItem(pageId) : null
  }
  if (!key.startsWith(widgetPrefix)) return null
  const named = decodedPair(key.slice(widgetPrefix.length))
  return named && widgetItem({ plugin: named[0], id: named[1] })
}

function decodedPair(encoded: string): readonly [string, string] | null {
  const parts = encoded.split(":")
  if (parts.length !== 2) return null
  const first = decodeId(parts[0])
  const second = decodeId(parts[1])
  return first === null || second === null ? null : [first, second]
}
