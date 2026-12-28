export interface Key {
  readonly usage: number
  readonly shift: boolean
}

const rows: readonly (readonly [first: number, plain: string, shifted: string])[] = [
  [0x04, "abcdefghijklmnopqrstuvwxyz", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"],
  [0x1e, "1234567890", "!@#$%^&*()"],
  [0x2c, " -=[]\\", " _+{}|"],
  [0x33, ";'`,./", ':"~<>?'],
]

const keys: ReadonlyMap<string, Key> = new Map(
  rows.flatMap(([first, plain, shifted]) => [
    ...[...shifted].map((letter, at) => [letter, { usage: first + at, shift: true }]),
    ...[...plain].map((letter, at) => [letter, { usage: first + at, shift: false }]),
  ]) as [string, Key][],
)

export type Typed = { readonly keys: readonly Key[] } | { readonly pasted: string }

export function typedByKeys(text: string): readonly Typed[] {
  const all: ({ keys: Key[] } | { pasted: string })[] = []
  for (const letter of text) {
    const key = keys.get(letter)
    const last = all.at(-1)
    if (key) {
      if (last && "keys" in last) last.keys.push(key)
      else all.push({ keys: [key] })
    } else if (last && "pasted" in last) last.pasted += letter
    else all.push({ pasted: letter })
  }
  return all
}
