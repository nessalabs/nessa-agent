import { expect, it, vi } from "vitest"
import { cardPage, type CardPlace, type PageCard } from "./card-page"

const line = (number: number, copy: string | null = null): PageCard => ({
  number,
  at: null,
  marks: [],
  textSize: 14,
  face: {
    kind: "line",
    text: "Here",
    copy,
    choices: [],
    picked: null,
    isWriting: false,
    drawing: null,
    trips: null,
    step: 0,
    guess: null,
    reply: null,
  },
})
const place = (x: number): CardPlace => ({
  corner: { x, y: 0 },
  tip: null,
  mouse: null,
  marks: [],
  isLeft: false,
  isTipLeft: false,
  isTipAbove: false,
  isAbove: false,
})
const size = { card: { width: 10, height: 10 }, labels: [] }

function bench(now: PageCard | null = null) {
  const waiting: ((place: CardPlace | null) => void)[] = []
  const host = {
    now: vi.fn(async () => now),
    sized: vi.fn(() => new Promise<CardPlace | null>((done) => waiting.push(done))),
    close: vi.fn(async () => {}),
    pick: vi.fn(async () => {}),
    copy: vi.fn(async () => {}),
    step: vi.fn(async () => {}),
    guess: vi.fn(async () => {}),
    click: vi.fn(async () => {}),
    takeKeys: vi.fn(async () => true),
    reply: vi.fn(async () => {}),
    holdKeys: vi.fn(async (): Promise<string | null> => "control-option"),
    resizeText: vi.fn(async () => {}),
  }
  return { host, waiting, page: cardPage(host) }
}
const settle = () => new Promise((done) => setTimeout(done))

it("[ONSCREEN-013|test|late-place] a place for an older card moves nothing", async () => {
  const { page, waiting } = bench()
  page.draw(line(1))
  page.measured(1, size)
  page.draw(line(2))
  page.measured(1, size)
  page.measured(2, size)
  expect(waiting).toHaveLength(2)
  waiting[0]?.(place(1))
  await settle()
  expect(page.snapshot().place).toBeNull()
  waiting[1]?.(place(2))
  await settle()
  expect(page.snapshot().place).toEqual(place(2))
})

it("[ONSCREEN-011|test|leaving] a card that leaves keeps its words until it has gone, and hears nothing more", async () => {
  const { page, waiting } = bench()
  page.draw(line(1))
  page.measured(1, size)
  waiting[0]?.(place(1))
  await settle()
  page.mouse({ x: 1, y: 1 })
  page.draw(null)
  page.mouse({ x: 2, y: 2 })
  page.measured(1, size)
  expect(page.snapshot()).toMatchObject({ isLeaving: true, mouse: null, card: line(1) })
  expect(waiting).toHaveLength(1)
  page.draw(line(2))
  expect(page.snapshot()).toMatchObject({ isLeaving: false, place: null })
})

it("[ONSCREEN-013|test|page-reload] a page that starts again reads its card, but not over a newer one", async () => {
  const late = bench(line(1))
  late.page.start()
  late.page.draw(line(2))
  await settle()
  expect(late.page.snapshot().card).toEqual(line(2))
  const { page } = bench(line(1))
  page.start()
  await settle()
  expect(page.snapshot().card).toEqual(line(1))
})

it("[ONSCREEN-010|test|copies] says whether the words were copied", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  const { page, host } = bench()
  page.draw(line(1, "Hi"))
  page.copy(1)
  await settle()
  expect(page.snapshot().copied).toBe("yes")
  page.draw(line(2, "Hi"))
  expect(page.snapshot().copied).toBe("no")
  host.copy.mockRejectedValue("no")
  page.copy(2)
  await settle()
  expect(page.snapshot().copied).toBe("failed")
})

it("[ONSCREEN-022|test|keys-to-hold] a card that asks says which keys to hold, and nothing when they are off", async () => {
  const asks = (number: number): PageCard => {
    const reply = {
      isTried: false,
      phase: "waiting",
      isFailed: false,
      longest: 9,
    } as const
    const card = line(number)
    return card.face.kind === "line" ? { ...card, face: { ...card.face, reply } } : card
  }
  const { page, host } = bench()
  page.draw(line(1))
  expect(host.holdKeys).not.toHaveBeenCalled()
  for (const [at, [keys, signs]] of [
    ["control-option", "⌃⌥"],
    ["off", ""],
    [null, ""],
  ].entries() as Iterable<[number, [string | null, string]]>) {
    host.holdKeys.mockResolvedValue(keys)
    page.draw(asks(at + 2))
    page.draw(asks(at + 2))
    await settle()
    expect(page.snapshot().holdKeys).toBe(signs)
  }
  expect(host.holdKeys).toHaveBeenCalledTimes(3)
})

it("[ONSCREEN-047|test|a-press-asks-for-the-next] a press on Aa asks for the next size, and the card shows what it is told", async () => {
  const { host, page } = bench()
  page.resizeText(false)
  expect(host.resizeText).not.toHaveBeenCalled()
  page.draw(line(1))
  page.resizeText(false)
  expect(host.resizeText).toHaveBeenLastCalledWith(16)
  expect(page.snapshot().card?.textSize).toBe(14)
  await settle()
  page.draw({ ...line(1), textSize: 28 })
  page.resizeText(false)
  expect(host.resizeText).toHaveBeenLastCalledWith(13)
  await settle()
  page.draw({ ...line(1), textSize: 14 })
  page.resizeText(false)
  page.resizeText(false)
  expect(host.resizeText).toHaveBeenLastCalledWith(19)
  page.resizeText(true)
  expect(host.resizeText).toHaveBeenLastCalledWith(13)
  page.draw(null)
  page.resizeText(false)
  expect(host.resizeText).toHaveBeenCalledTimes(5)
})

it("[ONSCREEN-047|test|press-after-press] presses build on each other until they are saved, and one that failed doesn't count", async () => {
  const { host, page } = bench()
  page.draw(line(1))
  page.resizeText(false)
  page.resizeText(false)
  page.draw({ ...line(1), textSize: 16 })
  page.resizeText(false)
  expect(host.resizeText).toHaveBeenLastCalledWith(23)
  await settle()
  page.draw({ ...line(1), textSize: 23 })

  host.resizeText.mockRejectedValueOnce(new Error("no room"))
  page.resizeText(false)
  expect(host.resizeText).toHaveBeenLastCalledWith(28)
  await settle()
  page.resizeText(false)
  expect(host.resizeText).toHaveBeenLastCalledWith(28)
})
