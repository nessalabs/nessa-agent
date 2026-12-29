import { visibleBox } from "../../../browser/browser-viewport"

export interface LinkOrigin {
  readonly link: HTMLElement
  readonly line: number
}

let latest: { readonly id: string; readonly origin: LinkOrigin } | null = null

const holds = (box: DOMRect, x: number, y: number) =>
  x >= box.left && x <= box.right && y >= box.top && y <= box.bottom

export function rememberOrigin(
  id: string,
  link: HTMLElement,
  at: { readonly x: number; readonly y: number },
): void {
  const line = Array.from(link.getClientRects()).findIndex((box) =>
    holds(box, at.x, at.y),
  )
  latest = { id, origin: { link, line: Math.max(0, line) } }
}

export function originOf(id: string): LinkOrigin | null {
  return latest?.id === id ? latest.origin : null
}

export function originBox({ link, line }: LinkOrigin): DOMRect | null {
  if (!link.isConnected || link.closest("[inert], [hidden]")) return null
  const boxes = link.getClientRects()
  const box = boxes[line] ?? boxes[0]
  return box && visibleBox(link, box) ? box : null
}

export const onOneLine = ({ link }: LinkOrigin): boolean =>
  link.getClientRects().length === 1
