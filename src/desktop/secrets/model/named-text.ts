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
