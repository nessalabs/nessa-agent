import { MARKS } from "./stroke"

export type Piece =
  | { readonly kind: "words"; readonly text: string }
  | { readonly kind: "screen"; readonly lines: string; readonly isOver: boolean }

const OPENS = /^ {0,3}(`{3,}|~{3,})(.*)$/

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

const DRAWS = new RegExp(`^\\s*(line|${MARKS.join("|")})\\s`, "m")

export const isDrawn = (lines: string): boolean => DRAWS.test(lines)

export const isShown = (lines: string): boolean => /^\s*(?!point\s|text\s)\S/m.test(lines)

export const saidIn = (lines: string): string =>
  Array.from(lines.matchAll(/^\s*say\s+(.+)$/gm), ([, said]) => said?.trim()).join(" ")
