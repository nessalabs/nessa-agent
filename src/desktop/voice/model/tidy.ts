const FILLER = /^(?:u+m+|u+h+|e+r+m+|h+m+|m+h*m+)$/i

const TOKEN = /^([^\p{L}\p{N}]*)([\p{L}\p{N}][\p{L}\p{N}'’-]*)?([^\p{L}\p{N}]*)$/u

export function tidy(text: string): string {
  const kept: string[] = []
  let previousWord = ""
  for (const raw of text.split(/\s+/)) {
    if (raw === "") continue
    const match = TOKEN.exec(raw)
    const word = match?.[2] ?? ""
    const trailing = match?.[3] ?? ""
    if (word && FILLER.test(word)) {
      if (/[.?!]/.test(trailing) && kept.length > 0)
        kept[kept.length - 1] =
          kept[kept.length - 1].replace(/[,;:]*$/, "") + trailing.replace(/[^.?!]/g, "")
      continue
    }
    if (word && word.toLowerCase() === previousWord && !(match?.[1] ?? "")) {
      if (trailing)
        kept[kept.length - 1] =
          kept[kept.length - 1].replace(/[^\p{L}\p{N}'’-]*$/u, "") + trailing
      continue
    }
    kept.push(raw)
    if (word) previousWord = word.toLowerCase()
    if (/[.?!]$/.test(raw)) previousWord = ""
  }
  const joined = kept
    .join(" ")
    .replace(/\s+([,.;:?!])/g, "$1")
    .replace(/^[,;:\s]+/, "")
    .trim()
  return joined.charAt(0).toUpperCase() + joined.slice(1)
}
