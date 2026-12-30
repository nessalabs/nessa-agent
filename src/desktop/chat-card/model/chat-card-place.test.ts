import { describe, expect, it } from "vitest"
import {
  betweenThem,
  followWay,
  cardMargin,
  placeChatCard,
  type CardAnchor,
  type Rect,
} from "./chat-card-place"

const card = { width: 304, height: 120 }
const windows = [
  { width: 1280, height: 800 },
  { width: 850, height: 700 },
  { width: 400, height: 500 },
  { width: 280, height: 100 },
]
const row = (left: number, top: number, width: number, height: number): Rect => ({
  left,
  top,
  right: left + width,
  bottom: top + height,
})
const over = (a: Rect, b: Rect) =>
  a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
const placedIn = (anchor: CardAnchor, window: (typeof windows)[number]) => {
  const spot = placeChatCard(anchor, card, window)
  return spot && { ...row(spot.x, spot.y, card.width, card.height), origin: spot.origin }
}
const placed = (anchor: CardAnchor) => {
  const box = placedIn(anchor, windows[0])
  if (!box) throw new Error("no room")
  return box
}

describe("where a chat’s card opens", () => {
  it("[CHATCARD-003|unit|inside] always inside the window", () => {
    for (const window of windows.slice(0, 3))
      for (let left = 0; left < window.width; left += 40)
        for (let top = 0; top < window.height; top += 40) {
          const at = row(left, top, 160, 30)
          const anchors: readonly CardAnchor[] = [
            { place: "side", at },
            { place: "under", at },
            { place: "text", at, textRight: at.right + 90, linksRight: at.right },
            { place: "pointer", at, titleRight: at.right, pointer: left + 20 },
            { place: "pointer", at, titleRight: at.right, pointer: null },
          ]
          for (const anchor of anchors) {
            const box = placedIn(anchor, window)
            if (box === null) continue
            expect(box.left).toBeGreaterThanOrEqual(cardMargin)
            expect(box.top).toBeGreaterThanOrEqual(cardMargin)
            expect(box.right).toBeLessThanOrEqual(window.width - cardMargin)
            expect(box.bottom).toBeLessThanOrEqual(window.height - cardMargin)
          }
        }
  })

  it("[CHATCARD-003|unit|side] beside the sidebar, over none of its rows", () => {
    for (let top = 0; top < 780; top += 28) {
      const box = placed({ place: "side", at: row(8, top, 240, 28) })
      expect(over(box, row(8, 0, 240, 800))).toBe(false)
    }
  })

  it("[CHATCARD-003|unit|pointer] never where a pointer moving up or down goes", () => {
    for (const width of [500, 700, 960])
      for (let pointer = 281; pointer < 280 + width; pointer += 13)
        for (const title of [40, 200, width]) {
          const at = row(280, 300, width, 52)
          const box = placed({
            place: "pointer",
            at,
            titleRight: at.left + title,
            pointer,
          })
          const inWay = pointer > box.left - 4 && pointer < box.right + 4
          const room = Math.max(pointer - 280, 1280 - pointer) > card.width + 40
          if (room) expect(inWay, `${width} ${pointer} ${title}`).toBe(false)
        }
  })

  it("[CHATCARD-003|unit|narrow] no window is so narrow that the card covers the pointer or a chat", () => {
    const seen = { shown: 0, none: 0 }
    for (let width = 300; width <= 1300; width += 20) {
      const window = { width, height: 700 }
      const list = row(8, 0, Math.min(240, width - 16), 700)
      const side = placedIn({ place: "side", at: row(8, 100, 240, 28) }, window)
      expect(side !== null && over(side, list), `side ${width}`).toBe(false)
      expect(side === null).toBe(width < 248 + 8 + card.width + cardMargin)
      const at = row(8, 300, width - 16, 52)
      for (let pointer = at.left + 1; pointer < at.right; pointer += 7)
        for (const title of [40, 200, width - 16]) {
          const anchor = { place: "pointer", at, titleRight: 8 + title, pointer } as const
          const box = placedIn(anchor, window)
          if (box === null) {
            seen.none += 1
            const room = Math.max(pointer, width - pointer)
            expect(room, `${width} ${pointer}`).toBeLessThan(card.width + 28)
            continue
          }
          seen.shown += 1
          const inWay = pointer > box.left - 4 && pointer < box.right + 4
          expect(inWay, `${width} ${pointer} ${title}`).toBe(false)
        }
    }
    expect(Math.min(seen.shown, seen.none)).toBeGreaterThan(0)
  })

  it("[CHATCARD-003|unit|column] beside the pointer over a narrow list with a wide pane after it", () => {
    const at = row(270, 160, 284, 44)
    for (let pointer = at.left + 1; pointer < at.right; pointer += 7) {
      const box = placed({ place: "pointer", at, titleRight: 340, pointer })
      expect(box.left).toBeGreaterThan(pointer)
    }
  })

  it("[CHATCARD-003|unit|text] beside the words, else beside the links, else under the link", () => {
    const at = row(300, 200, 120, 20)
    const text = (textRight: number, linksRight: number) =>
      placed({ place: "text", at, textRight, linksRight })
    expect(text(700, 420).left).toBe(716)
    expect(text(1200, 420).left).toBe(434)
    expect(text(1200, 1100)).toMatchObject({ left: 294, top: 226 })
  })

  it("[CHATCARD-003|unit|under] under a tab, or above it at the window’s end", () => {
    expect(placed({ place: "under", at: row(300, 8, 160, 30) })).toMatchObject({
      left: 300,
      top: 44,
    })
    const low = row(300, 760, 160, 30)
    expect(over(placed({ place: "under", at: low }), low)).toBe(false)
  })

  it("[CHATCARD-001|unit|between] the way from a chat to its card keeps the card", () => {
    const at = row(8, 100, 240, 28)
    const beside = row(256, 94, 304, 120)
    expect(betweenThem({ x: 252, y: 110 }, at, beside)).toBe(true)
    expect(betweenThem({ x: 252, y: 160 }, at, beside)).toBe(false)
    const tab = row(300, 8, 160, 30)
    const under = row(300, 44, 304, 120)
    expect(betweenThem({ x: 340, y: 41 }, tab, under)).toBe(true)
    expect(betweenThem({ x: 540, y: 41 }, tab, under)).toBe(false)
  })

  it("[CHATCARD-001|unit|way] a pointer on its way to the card is told from one going down", () => {
    const beside = row(256, 94, 304, 91)
    const heads = (from: readonly [number, number], to: readonly [number, number]) =>
      followWay(
        { from: { x: from[0], y: from[1] }, toCard: false },
        { x: to[0], y: to[1] },
        beside,
      ).toCard
    expect(heads([60, 112], [80, 118])).toBe(true)
    expect(heads([200, 130], [212, 140])).toBe(true)
    for (let drift = -3; drift <= 3; drift++)
      for (let y = 100; y < 400; y += 20)
        expect(heads([60, y], [60 + drift, y + 20])).toBe(false)
    expect(heads([200, 130], [190, 130])).toBe(false)
    const under = row(300, 44, 304, 91)
    const up = followWay(
      { from: { x: 340, y: 20 }, toCard: false },
      { x: 344, y: 30 },
      under,
    )
    expect(up.toCard).toBe(true)
    expect(followWay(up, { x: 345, y: 30 }, under)).toBe(up)
    expect(followWay(up, { x: 350, y: 30 }, null).toCard).toBe(false)
    expect(followWay(null, { x: 350, y: 30 }, under).toCard).toBe(false)
  })
})
