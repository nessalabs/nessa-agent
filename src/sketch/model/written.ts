import { boxOf, COLORS, MARKS, type Spot, type Stroke } from "./stroke"
import { textChangeIn, type TextChange } from "./text-size"

export interface Sign {
  readonly title: string
  readonly rows: readonly {
    readonly line: string
    readonly color: string
    readonly text: string
    readonly time?: string
  }[]
  readonly source: string
}

export interface Choice {
  readonly label: string
  readonly means: string
}

export interface Written {
  readonly say: string
  readonly point?: Spot
  readonly strokes: readonly Stroke[]
  readonly choices: readonly Choice[]
  readonly sign?: Sign
  readonly textSize?: TextChange
  readonly skipped: readonly string[]
}

export type Piece =
  | { readonly kind: "words"; readonly text: string }
  | { readonly kind: "screen"; readonly lines: string; readonly isOver: boolean }

const PARTS = 1_000
const MOST_STROKES = 120
const MOST_SPOTS = 40
const MOST_CHOICES = 5
const MOST_ROWS = 4
const LONGEST = {
  say: 400,
  label: 24,
  choice: 60,
  means: 140,
  title: 40,
  source: 60,
  line: 5,
  row: 32,
  time: 8,
}

const OPENS = /^ {0,3}(`{3,}|~{3,})(.*)$/
const SPOT = /^(\d{1,4})(?:\.\d+)?,(\d{1,4})(?:\.\d+)?$/
const COLOR = /^#[0-9a-f]{6}$/i

const isIn = <T extends string>(all: readonly T[], word: string): word is T =>
  (all as readonly string[]).includes(word)

const fits = (text: string | undefined, most: number): text is string =>
  text !== undefined && text !== "" && [...text].length <= most

function spotsIn(words: readonly string[]): readonly Spot[] | null {
  const spots = words.map((word): Spot | null => {
    const [, x, y] = SPOT.exec(word) ?? []
    const spot = { x: Number(x), y: Number(y) }
    return spot.x <= PARTS && spot.y <= PARTS ? spot : null
  })
  return spots.some((spot) => spot === null) ? null : (spots as Spot[])
}

function strokeIn(kind: string, rest: string): Stroke | null {
  const [drawn = "", ...labels] = rest.split("|")
  const words = drawn
    .replaceAll(/\s*,\s*/g, ",")
    .trim()
    .split(/\s+/)
  const [first = ""] = words
  const color = isIn(COLORS, first) ? first : undefined
  const spots = spotsIn(color ? words.slice(1) : words)
  const [from, to] = spots ?? []
  const label = labels.length ? labels.join("|").trim() : undefined
  if (!spots || !from || !to) return null
  const given = { ...(color ? { color } : {}), ...(label ? { label } : {}) }
  if (label !== undefined && !fits(label, LONGEST.label)) return null
  if (kind === "line") {
    if (spots.length > MOST_SPOTS) return null
    const { x, y, right, bottom } = boxOf(spots)
    return { kind, from: { x, y }, to: { x: right, y: bottom }, path: spots, ...given }
  }
  const isPlace = from.x !== to.x || from.y !== to.y
  return isIn(MARKS, kind) && spots.length === 2 && isPlace
    ? { kind, from, to, ...given }
    : null
}

const wholeWords = (line: string): string => line.slice(0, line.search(/\s\S*$/) + 1)

interface Reading {
  say: string
  point?: Spot
  strokes: Stroke[]
  choices: Choice[]
  sign?: { title: string; rows: Sign["rows"][number][]; source: string }
  textSize?: TextChange
}

function rowIn(rest: string): Sign["rows"][number] | null {
  const [named = "", text, time, ...more] = rest.split("|").map((part) => part.trim())
  const [line, color, ...others] = named.split(/\s+/)
  const isRow = fits(line, LONGEST.line) && color !== undefined && COLOR.test(color)
  if (!isRow || others.length || more.length || !fits(text, LONGEST.row)) return null
  if (time === undefined) return { line, color, text }
  return fits(time, LONGEST.time) ? { line, color, text, time } : null
}

function took(so: Reading, line: string): boolean {
  const [, word = "", rest = ""] = /^(\S+)\s*(.*)$/.exec(line) ?? []
  switch (word) {
    case "say": {
      const say = so.say && rest ? `${so.say} ${rest}` : so.say || rest
      const isWhole = fits(say, LONGEST.say)
      so.say = isWhole
        ? say
        : wholeWords([...`${say} `].slice(0, LONGEST.say + 1).join("")).trim()
      return rest !== "" && isWhole
    }
    case "point": {
      const spots = spotsIn([rest.replaceAll(/\s*,\s*/g, ",").trim()])
      if (!spots?.[0]) return false
      so.point = spots[0]
      return true
    }
    case "choice": {
      const [label, ...more] = rest.split("|").map((part) => part.trim())
      const means = more.join("|")
      if (
        so.choices.length === MOST_CHOICES ||
        !fits(label, LONGEST.choice) ||
        [...means].length > LONGEST.means ||
        so.choices.some((choice) => choice.label === label)
      )
        return false
      so.choices.push({ label, means })
      return true
    }
    case "text": {
      const change = textChangeIn(rest)
      if (so.textSize !== undefined || change === null) return false
      so.textSize = change
      return true
    }
    case "sign":
      if (so.sign || !fits(rest, LONGEST.title)) return false
      so.sign = { title: rest, rows: [], source: "" }
      return true
    case "stop": {
      const row = rowIn(rest)
      if (!so.sign || !row || so.sign.rows.length === MOST_ROWS) return false
      so.sign.rows.push(row)
      return true
    }
    case "from":
      if (!so.sign || !fits(rest, LONGEST.source)) return false
      so.sign.source = rest
      return true
    default: {
      const stroke = so.strokes.length < MOST_STROKES && strokeIn(word, rest)
      if (!stroke) return false
      so.strokes.push(stroke)
      return true
    }
  }
}

export function readWritten(lines: string, isOver: boolean): Written {
  const so: Reading = { say: "", strokes: [], choices: [] }
  const skipped: string[] = []
  const all = lines.split("\n")
  all.forEach((given, at) => {
    const isHalf = !isOver && at === all.length - 1
    if (isHalf && !/^\s*say\s/.test(given)) return
    const line = (isHalf ? wholeWords(given) : given).trim()
    if (line === "" || (isHalf && line === "say")) return
    if (!took(so, line) && !isHalf) skipped.push(line)
  })
  return { ...so, skipped }
}

export function piecesOf(text: string, isWriting: boolean): readonly Piece[] {
  const pieces: Piece[] = []
  const lines = text.split("\n")
  let words: string[] = []
  let screen: string[] = []
  let open: { readonly mark: string; readonly isScreen: boolean } | null = null
  const end = () => {
    if (words.some((line) => line.trim()))
      pieces.push({ kind: "words", text: words.join("\n") })
    words = []
  }
  lines.forEach((ended, at) => {
    const line = ended.endsWith("\r") ? ended.slice(0, -1) : ended
    const isLast = at === lines.length - 1
    const [, mark = "", after = ""] = OPENS.exec(line) ?? []
    if (open) {
      const closes = mark.startsWith(open.mark) && !after.trim()
      if (!open.isScreen) words.push(ended)
      else if (closes) {
        pieces.push({ kind: "screen", lines: screen.join("\n"), isOver: true })
        screen = []
      } else if (!(isWriting && isLast && /^ {0,3}[`~]+$/.test(line))) screen.push(line)
      else screen.push("")
      if (closes) open = null
      return
    }
    const name = after.trim()
    const isMark = mark !== "" && !(mark.startsWith("`") && after.includes("`"))
    const isScreen = isMark && name === "screen"
    const isMaybe = isWriting && isLast && isMark && "screen".startsWith(name)
    if (isMark && !isMaybe) open = { mark, isScreen }
    if (isScreen) {
      open = { mark, isScreen }
      end()
    } else if (!isMaybe) words.push(ended)
  })
  end()
  if (screen.length || (open as { isScreen: boolean } | null)?.isScreen)
    pieces.push({ kind: "screen", lines: screen.join("\n"), isOver: !isWriting })
  return pieces
}
