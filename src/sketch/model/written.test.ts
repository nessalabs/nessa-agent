import { expect, it } from "vitest"

import desk from "../../../protocol/product/areas/desk/schema.json"
import { isDrawn, isShown, piecesOf, saidIn } from "./pieces"
import { readWritten } from "./written"

const house = `say Here is a house.
line red 390,470 500,290 610,470
box brown 400,470 600,760
box 475,640 525,760 | Door
point 500,700
arrow blue 700,700 540, 700`

const sign = `sign Uptown trains
stop Q #FCCC0A | 96 St | 4 min
stop R #FCCC0A | Forest Hills
from the MTA’s live times`

it("[ONSCREEN-040|test|one-line-one-thing] every line of a block is one thing on the screen", () => {
  expect(readWritten(house, true)).toEqual({
    say: "Here is a house.",
    point: { x: 500, y: 700 },
    strokes: [
      {
        kind: "line",
        color: "red",
        from: { x: 390, y: 290 },
        to: { x: 610, y: 470 },
        path: [
          { x: 390, y: 470 },
          { x: 500, y: 290 },
          { x: 610, y: 470 },
        ],
      },
      {
        kind: "box",
        color: "brown",
        from: { x: 400, y: 470 },
        to: { x: 600, y: 760 },
      },
      { kind: "box", from: { x: 475, y: 640 }, to: { x: 525, y: 760 }, label: "Door" },
      { kind: "arrow", color: "blue", from: { x: 700, y: 700 }, to: { x: 540, y: 700 } },
    ],
    choices: [],
    skipped: [],
  })
  expect(
    readWritten("say When?\nchoice Tomorrow at 7 | Before the sun\nchoice Tonight", true),
  ).toMatchObject({
    choices: [
      { label: "Tomorrow at 7", means: "Before the sun" },
      { label: "Tonight", means: "" },
    ],
  })
  expect(readWritten(sign, true).sign).toEqual({
    title: "Uptown trains",
    rows: [
      { line: "Q", color: "#FCCC0A", text: "96 St", time: "4 min" },
      { line: "R", color: "#FCCC0A", text: "Forest Hills" },
    ],
    source: "the MTA’s live times",
  })
})

it("[ONSCREEN-040|test|as-it-is-written] what shows only grows while it is written, and ends as the whole block", () => {
  for (const block of [house, sign]) {
    const whole = readWritten(block, true)
    for (let at = 0; at <= block.length; at += 1) {
      const so = readWritten(block.slice(0, at), false)
      expect(so.skipped).toEqual([])
      expect(whole.say.startsWith(so.say)).toBe(true)
      expect(whole.strokes.slice(0, so.strokes.length)).toEqual(so.strokes)
      expect(whole.sign?.rows.slice(0, so.sign?.rows.length ?? 0) ?? []).toEqual(
        so.sign?.rows ?? [],
      )
    }
    expect(readWritten(`${block}\n`, false)).toEqual(whole)
  }
  expect(readWritten("say Here is a ho", false).say).toBe("Here is a")
  expect(readWritten("line 1,1 20", false).strokes).toEqual([])
})

it("[ONSCREEN-040|test|unread-lines] a line that can't be read is skipped and named, and the rest shows", () => {
  const wrong = [
    "say",
    "line pink 1,1 2,2",
    "line 1,1",
    "line 1,1 2000,2",
    "line 1,1 two,2",
    "box 1,1 1,1",
    "circle 1,1 2,2 3,3",
    "arrow 1,1 2,2 | A label that is far too long to fit",
    "point 1",
    "stop Q #FCCC0A | 96 St",
    "from nowhere",
    "choice",
    "dance",
    "constructor 1,1 2,2",
    `say ${"a".repeat(401)}`,
  ]
  const so = readWritten(["say Hello.", ...wrong, "line 1,1 2,2"].join("\n"), true)
  expect(so.say).toBe("Hello.")
  expect(so.strokes).toHaveLength(1)
  expect(so.skipped).toEqual(wrong)
  expect(
    readWritten("choice A\nchoice A\nsign One\nsign Two\nstop Q red | There", true)
      .skipped,
  ).toEqual(["choice A", "sign Two", "stop Q red | There"])
})

it("[ONSCREEN-040|test|no-end] a block holds no more than a screen can", () => {
  const many = Array.from({ length: 500 }, () => "line 1,1 2,2").join("\n")
  expect(readWritten(many, true).strokes).toHaveLength(120)
  const long = `line ${Array.from({ length: 41 }, () => "1,1").join(" ")}`
  expect(readWritten(long, true)).toMatchObject({ strokes: [], skipped: [long] })
})

it("[ONSCREEN-043|test|never-the-lines] the lines are kept apart from the words around them, however far they are", () => {
  const text = `Look.\n\n\`\`\`screen\n${house}\n\`\`\`\nDone.\n\`\`\`ts\nsay no\n\`\`\`\n`
  expect(piecesOf(text, false)).toEqual([
    { kind: "words", text: "Look.\n" },
    { kind: "screen", lines: house, isOver: true },
    { kind: "words", text: "Done.\n```ts\nsay no\n```\n" },
  ])
  for (let at = 0; at <= text.length; at += 1) {
    const words = piecesOf(text.slice(0, at), true)
      .flatMap((piece) => (piece.kind === "words" ? [piece.text] : []))
      .join("\n")
    expect(words).not.toMatch(/screen|line|point/)
  }
  expect(piecesOf("```screen\nsay Hi", false)).toEqual([
    { kind: "screen", lines: "say Hi", isOver: true },
  ])
  expect(piecesOf("```screen", true)).toEqual([
    { kind: "screen", lines: "", isOver: false },
  ])
  expect(piecesOf("````md\n```screen\nsay Hi\n```\n````", false)).toHaveLength(1)
  expect(piecesOf("Plain words.", true)).toEqual([
    { kind: "words", text: "Plain words." },
  ])
})

it("[ONSCREEN-040|test|what-fits] words that are too many are cut, and never leave again while they are written", () => {
  const long = `say ${"many words ".repeat(40)}`
  let before = ""
  for (let at = 0; at <= long.length; at += 1) {
    const { say, skipped } = readWritten(long.slice(0, at), false)
    expect(say.startsWith(before)).toBe(true)
    expect(skipped).toEqual([])
    before = say
  }
  const { say, skipped } = readWritten(long, true)
  expect(say).toBe(before)
  expect([...say].length).toBeGreaterThan(390)
  expect(skipped).toEqual([long.trim()])
})

it("[ONSCREEN-025|test|same-sign] a written sign holds what the protocol's sign holds, and no more", () => {
  const { ScreenTrips, TripRow } = desk.$defs
  const most = (length: number) => "a".repeat(length)
  const signOf = (
    title: number,
    line: number,
    text: number,
    time: number,
    from: number,
  ) =>
    readWritten(
      `sign ${most(title)}\nstop ${most(line)} #FCCC0A | ${most(text)} | ${most(time)}\nfrom ${most(from)}`,
      true,
    )
  const { title, source, rows } = ScreenTrips.properties
  const { line, text, time } = TripRow.properties
  const limits = [title, line, text, time, source].map(({ maxLength }) => maxLength)
  const [a = 0, b = 0, c = 0, d = 0, e = 0] = limits
  expect(signOf(a, b, c, d, e).skipped).toEqual([])
  for (let over = 1; over < limits.length; over += 1) {
    const [a = 0, b = 0, c = 0, d = 0, e = 0] = limits.map((most, at) =>
      at === over ? most + 1 : most,
    )
    expect(signOf(a, b, c, d, e).skipped).toHaveLength(1)
  }
  expect(readWritten(`sign ${most(title.maxLength + 1)}`, true).sign).toBeUndefined()
  const many = Array.from({ length: rows.maxItems + 1 }, () => "stop Q #FCCC0A | There")
  expect(readWritten(["sign One", ...many].join("\n"), true).skipped).toHaveLength(1)
})

it("[ONSCREEN-043|test|known-before-it-is-drawn] what a block says and whether it draws are known without reading it whole", () => {
  for (const block of [
    house,
    sign,
    "say When?\nsay Today?\nchoice Now | line",
    "point 5,5",
  ]) {
    const { say, strokes } = readWritten(block, true)
    expect([saidIn(block), isDrawn(block)]).toEqual([say, strokes.length > 0])
    expect(isShown(block)).toBe(block !== "point 5,5")
  }
  expect(isShown("\n  point 5,5\ntext larger\n")).toBe(false)
})
