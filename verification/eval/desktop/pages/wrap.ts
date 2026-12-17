import assert from "node:assert/strict"
import type { Locator } from "playwright"

interface Box {
  readonly left: number
  readonly top: number
  readonly right: number
  readonly bottom: number
}

export interface WrapReading {
  readonly card: Box
  readonly lead: Box
  readonly actions: Box
  readonly overflow: number
}

export async function readWrap(
  card: Locator,
  lead: string,
  actions: string,
): Promise<WrapReading> {
  const reading = await card.evaluate(
    (element, selectors) => {
      const box = (node: Element | null) => {
        if (!node) return null
        const { left, top, right, bottom } = node.getBoundingClientRect()
        return { left, top, right, bottom }
      }
      return {
        card: box(element),
        lead: box(element.querySelector(selectors.lead)),
        actions: box(element.querySelector(selectors.actions)),
        overflow: element.scrollWidth - element.clientWidth,
      }
    },
    { lead, actions },
  )
  const { card: cardBox, lead: leadBox, actions: actionsBox } = reading
  assert.ok(
    cardBox && leadBox && actionsBox,
    `${lead} and ${actions} are drawn: ${JSON.stringify(reading)}`,
  )
  return { card: cardBox, lead: leadBox, actions: actionsBox, overflow: reading.overflow }
}

export async function narrow(card: Locator, width: number): Promise<void> {
  await card.evaluate((element, px) => {
    if (element instanceof HTMLElement) element.style.width = `${px}px`
  }, width)
}

function inside(reading: WrapReading, label: string): void {
  const { card, actions } = reading
  assert.ok(
    actions.left >= card.left - 1 &&
      actions.right <= card.right + 1 &&
      actions.bottom <= card.bottom + 1,
    `${label}: the actions stay inside the card ${JSON.stringify(reading)}`,
  )
  assert.ok(reading.overflow <= 1, `${label}: nothing overflows the card`)
}

export function assertBeside(reading: WrapReading, label: string): void {
  const { lead, actions } = reading
  assert.ok(
    actions.top < lead.bottom && actions.bottom > lead.top,
    `${label}: the actions share the row with ${JSON.stringify(reading)}`,
  )
  assert.ok(
    actions.left >= lead.right - 1,
    `${label}: the actions sit after the text ${JSON.stringify(reading)}`,
  )
  inside(reading, label)
}

export function assertUnder(reading: WrapReading, label: string): void {
  const { lead, actions } = reading
  assert.ok(
    actions.top >= lead.bottom - 1,
    `${label}: the actions move under the text ${JSON.stringify(reading)}`,
  )
  assert.ok(
    Math.abs(actions.left - lead.left) <= 1 && actions.right >= lead.right - 1,
    `${label}: the actions span the text's full width ${JSON.stringify(reading)}`,
  )
  inside(reading, label)
}
