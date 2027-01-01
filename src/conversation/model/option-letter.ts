export const optionLetter = (index: number) =>
  index < 26 ? String.fromCharCode(65 + index) : String(index + 1)

export function letterAt(typed: string, count: number): number {
  const at = /^[a-z]$/i.test(typed) ? typed.toUpperCase().charCodeAt(0) - 65 : -1
  return at < count ? at : -1
}
