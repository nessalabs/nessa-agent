import type { Locator } from "playwright"

interface Box {
  readonly left: number
  readonly top: number
  readonly right: number
  readonly bottom: number
}

export interface CardParts {
  readonly title: Box | null
  readonly titleLine: { readonly top: number; readonly bottom: number } | null
  readonly actions: Box | null
  readonly buttons: readonly (Box | null)[]
  readonly close: Box | null
}

export function readCardParts(card: Locator): Promise<CardParts> {
  return card.evaluate((element) => {
    const box = (node: Element | null) => {
      if (!node) return null
      const { left, top, right, bottom } = node.getBoundingClientRect()
      return { left, top, right, bottom }
    }
    const title = element.querySelector(".agent-mark-card-text > h3")
    const first = title?.firstChild ?? null
    const range = document.createRange()
    if (first) {
      range.setStart(first, 0)
      range.setEnd(first, 1)
    }
    const line = first ? range.getClientRects()[0] : undefined
    return {
      title: box(title),
      titleLine: line ? { top: line.top, bottom: line.bottom } : null,
      actions: box(element.querySelector(".agent-mark-card-actions")),
      buttons: Array.from(
        element.querySelectorAll(".agent-mark-card-actions > .agent-action-card-button"),
      ).map(box),
      close: box(element.querySelector(".agent-mark-card-close")),
    }
  })
}

export function inlineCloseFindings(parts: CardParts): string[] {
  const last = parts.buttons.at(-1)
  if (!parts.close || !last)
    return [`close and buttons are drawn: ${JSON.stringify(parts)}`]
  return parts.close.left >= last.right - 1
    ? []
    : [`the close follows the buttons on their row: ${JSON.stringify(parts)}`]
}

export function narrowCardFindings(parts: CardParts): string[] {
  const { title, titleLine, actions, close } = parts
  const buttons = parts.buttons.filter((each): each is Box => each !== null)
  if (!title || !titleLine || !actions || !close || buttons.length === 0)
    return [`title, buttons and close are drawn: ${JSON.stringify(parts)}`]
  const findings: string[] = []
  const widths = buttons.map((each) => each.right - each.left)
  if (Math.max(...widths) - Math.min(...widths) > 1)
    findings.push(`the buttons share their row equally: widths ${JSON.stringify(widths)}`)
  if (
    Math.abs(buttons[0].left - actions.left) > 1 ||
    Math.abs(buttons[buttons.length - 1].right - actions.right) > 1
  )
    findings.push(`the buttons fill their row: ${JSON.stringify(parts)}`)
  const lineMiddle = (titleLine.top + titleLine.bottom) / 2
  const closeMiddle = (close.top + close.bottom) / 2
  if (Math.abs(lineMiddle - closeMiddle) > 1)
    findings.push(
      `the close sits on the title's first line: ${closeMiddle - lineMiddle} px off`,
    )
  if (close.left < title.right || close.bottom > actions.top)
    findings.push(`the close clears the title and the buttons: ${JSON.stringify(parts)}`)
  if (Math.abs(close.right - actions.right) > 1)
    findings.push(`the close ends on the buttons' edge: ${JSON.stringify(parts)}`)
  return findings
}
