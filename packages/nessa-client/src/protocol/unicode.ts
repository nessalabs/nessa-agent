const unpairedSurrogate = /\p{Surrogate}/u

export function wellFormedText(text: string): boolean {
  return !unpairedSurrogate.test(text)
}
