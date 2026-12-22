const longCharacters = 600
const longLines = 8
const openingCharacters = 280

export function openingOf(text: string): string | null {
  const whole = text.trim()
  if (whole.length <= longCharacters && whole.split("\n").length <= longLines) return null
  const paragraph = whole.split(/\n\s*\n/, 1)[0] ?? ""
  const characters = Array.from(paragraph)
  if (characters.length <= openingCharacters) return `${paragraph.trimEnd()} …`
  const start = characters.slice(0, openingCharacters).join("")
  const word = start.search(/\s\S*$/)
  return `${(word > 0 ? start.slice(0, word) : start).trimEnd()} …`
}
