export interface NamedPart {
  readonly value: string
  readonly name: string
}

const written = /\$(?:([A-Z][A-Z0-9_]{0,63})\b|\{([A-Z][A-Z0-9_]{0,63})\})/g

export function namesWrittenIn(text: string): readonly string[] {
  return [
    ...new Set(
      Array.from(text.matchAll(written), ([, plain, held]) => plain ?? held ?? ""),
    ),
  ]
}

function told(names: readonly string[]): string {
  const all = names.map((name) => `$${name}`)
  const list =
    all.length < 2 ? all.join("") : `${all.slice(0, -1).join(", ")} and ${all.at(-1)}`
  return all.length === 1
    ? `${list} is a key kept by Nessa. Run commands that need it with run_with_secrets.`
    : `${list} are keys kept by Nessa. Run commands that need them with run_with_secrets.`
}

export function withKeysNamed(
  text: string,
  secrets: readonly NamedPart[],
  given: readonly string[] = [],
): string {
  const longestFirst = [...secrets].sort((a, b) => b.value.length - a.value.length)
  const named = longestFirst.reduce(
    (now, { value, name }) => now.split(value).join(`$${name}`),
    text,
  )
  const names = [...new Set([...secrets.map(({ name }) => name), ...given])]
  const already = new Set(
    named
      .split("\n")
      .filter((line) => line.includes(" kept by Nessa. Run commands that need "))
      .flatMap(namesWrittenIn),
  )
  const missing = names.filter((name) => !already.has(name))
  return missing.length === 0 ? named : `${named.trimEnd()}\n\n${told(missing)}`
}

const codeIn = /(```[\s\S]*?(?:```|$)|(`+)[\s\S]*?\2)/

export function withNamesOutOfMaths(text: string, names: ReadonlySet<string>): string {
  if (names.size === 0 || !text.includes("$")) return text
  let drawn = ""
  let rest = text
  while (rest) {
    const code = codeIn.exec(rest)
    const prose = code ? rest.slice(0, code.index) : rest
    drawn += prose.replace(written, (whole, plain?: string, held?: string) =>
      names.has(plain ?? held ?? "") ? `\\${whole}` : whole,
    )
    if (!code) break
    drawn += code[0]
    rest = rest.slice(code.index + code[0].length)
  }
  return drawn
}

export function splitAtNames(
  text: string,
  names: ReadonlySet<string>,
): readonly (string | { readonly name: string })[] {
  const parts: (string | { readonly name: string })[] = []
  let from = 0
  for (const match of text.matchAll(written)) {
    const name = match[1] ?? match[2] ?? ""
    if (!names.has(name)) continue
    if (match.index > from) parts.push(text.slice(from, match.index))
    parts.push({ name })
    from = match.index + match[0].length
  }
  if (from < text.length) parts.push(text.slice(from))
  return parts
}

export function withoutTheTellingLine(text: string): {
  readonly text: string
  readonly names: ReadonlySet<string>
} {
  let rest = text
  const all = new Set<string>()
  for (;;) {
    const at = rest.lastIndexOf("\n\n")
    const line = rest.slice(at + 2)
    const names = at < 0 ? [] : namesWrittenIn(line)
    if (names.length === 0 || told(names) !== line) return { text: rest, names: all }
    for (const name of names) all.add(name)
    rest = rest.slice(0, at)
  }
}
