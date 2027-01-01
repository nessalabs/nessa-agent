export const optionLetter = (index: number) =>
  index < 26 ? String.fromCharCode(65 + index) : String(index + 1)

export function letterAt(typed: string, count: number): number {
  const letter = typed.trim().toUpperCase()
  const at = /^[A-Z]$/.test(letter) ? letter.charCodeAt(0) - 65 : -1
  return at < count ? at : -1
}

export function optionNamed<Option>(
  options: readonly Option[],
  typed: string,
): Option | undefined {
  return options[letterAt(typed, options.length)]
}
