export const tokenPatterns = {
  typescript:
    /\/\/[^\n]*|\/\*[\s\S]*?\*\/|"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`(?:[^`\\]|\\.)*`|[A-Za-z_$][\w$]*|\d[\w.]*|\S/g,
  rust: /\/\/[^\n]*|\/\*[\s\S]*?\*\/|r#"[\s\S]*?"#|b?"(?:[^"\\]|\\[\s\S])*"|'(?:[^'\\]|\\.[^']*)'|'[A-Za-z_]\w*|(?:r#)?[A-Za-z_]\w*|\d[\w.]*|\S/g,
}

const mergedMark = /_?merged\d+/i

function wordsOf(source, language) {
  const tokens = []
  for (const match of source.matchAll(tokenPatterns[language])) {
    const text = match[0]
    if (text.startsWith("//") || text.startsWith("/*")) continue
    if (text === ",") continue
    if (text === "|" && /^[=(:<]$/.test(tokens.at(-1)?.text ?? "=")) continue
    tokens.push({ text, start: match.index })
  }
  return tokens
}

const isName = (text) => /^(?:r#)?[A-Za-z_$]/.test(text) && !/^(?:r#|b)"/.test(text)
const isBrace = (text) => text === "{" || text === "}"
const isText = (text) => /^["'`]/.test(text)

export function declaredRenames(before, after, language) {
  const old = wordsOf(before, language)
  const next = wordsOf(after, language)
  const names = []
  const texts = []
  let one = 0
  let other = 0
  while (one < old.length || other < next.length) {
    const from = old[one]?.text ?? ""
    const to = next[other]?.text ?? ""
    if (from !== to && isBrace(from) !== isBrace(to)) {
      if (isBrace(from)) one += 1
      else other += 1
      continue
    }
    const change = { start: old[one]?.start, from, to: to.replace(mergedMark, "") }
    if (from !== to)
      if (isName(from) && isName(to)) names.push(change)
      else if (isText(from) && isText(to)) texts.push(change)
      else if (!/^\d/.test(from) || !/^\d/.test(to))
        throw new Error(
          `the generated ${language} differs in more than names, at ` +
            `"${near(old, one)}" and "${near(next, other)}"`,
        )
    one += 1
    other += 1
  }
  return { names, texts }
}

const near = (tokens, index) =>
  tokens
    .slice(Math.max(0, index - 6), index + 4)
    .map(({ text }) => text)
    .join(" ")
