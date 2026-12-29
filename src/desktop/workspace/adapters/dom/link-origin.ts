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

export function lineText({ link, line }: LinkOrigin): {
  readonly text: string
  readonly left: number
} | null {
  const boxes = link.getClientRects()
  const box = boxes[line]
  if (boxes.length < 2 || !box) return null
  const middle = (box.top + box.bottom) / 2
  const texts = document.createTreeWalker(link, NodeFilter.SHOW_TEXT)
  const range = document.createRange()
  let text = ""
  let left = box.left
  while (texts.nextNode()) {
    const { data } = texts.currentNode as Text
    for (let at = 0; at < data.length; at++) {
      range.setStart(texts.currentNode, at)
      range.setEnd(texts.currentNode, at + 1)
      const letter = range.getBoundingClientRect()
      if (!letter.width || letter.top > middle || letter.bottom < middle) continue
      if (!text) left = letter.left
      text += data[at]
    }
  }
  return { text, left }
}
