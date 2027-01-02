export const optionLetter = (index: number) =>
  index < 26 ? String.fromCharCode(65 + index) : String(index + 1)

export function letterAt(typed: string, count: number): number {
  const letter = typed.trim().toUpperCase()
  const at = /^[A-Z]$/.test(letter) ? letter.charCodeAt(0) - 65 : -1
  return at < count ? at : -1
}

export function optionNamed<Option extends { readonly label: string }>(
  options: readonly Option[],
  typed: string,
): Option | undefined {
  const at = letterAt(typed, 26)
  if (at < 0) return undefined
  const letter = optionLetter(at)
  return options.find(({ label }) => label.trim().toUpperCase() === letter) ?? options[at]
}

export function shownLetter(
  options: readonly { readonly label: string }[],
  index: number,
): string | undefined {
  const letter = optionLetter(index)
  const named = optionNamed(options, letter)
  return named === undefined || named === options[index] ? letter : undefined
}

export const ANSWER_HINT = "Type a letter or your own answer"
