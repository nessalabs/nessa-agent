export const tokenPatterns = {
  typescript:
    /\/\/[^\n]*|\/\*[\s\S]*?\*\/|"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`(?:[^`\\]|\\.)*`|[A-Za-z_$][\w$]*|\d[\w.]*|\S/g,
  rust: /\/\/[^\n]*|\/\*[\s\S]*?\*\/|b?r(#*)"[\s\S]*?"\1|b?"(?:[^"\\]|\\[\s\S])*"|'(?:[^'\\]|\\.[^']*)'|'[A-Za-z_]\w*|(?:r#)?[A-Za-z_]\w*|\d[\w.]*|\S/g,
}

const mergedMark = /_?merged\d+/i

function wordsOf(source, language) {
  const tokens = []
  const borrows = language === "rust" ? "use" : "import"
  let borrowing = false
  let borrowed = false
  for (const match of source.matchAll(tokenPatterns[language])) {
    const text = match[0]
    if (text.startsWith("//") || text.startsWith("/*")) continue
    const starts = tokens.length === 0 || /^[;}\]]$/.test(tokens.at(-1).text)
    if (text === borrows && (starts || borrowed)) borrowing = true
    borrowed = borrowing
    if (borrowing) {
      const ends = language === "rust" ? text === ";" : isText(text)
      if (ends) borrowing = false
      continue
    }
    if (text === "," || (text === ";" && language === "typescript")) continue
    if (text === "|" && /^[=(:<]$/.test(tokens.at(-1)?.text ?? "=")) continue
    tokens.push({ text, start: match.index })
  }
  return tokens
}

const isName = (text) => /^(?:r#)?[A-Za-z_$]/.test(text) && !/^b?(?:r#*)?"/.test(text)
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
    const inList = isText(old[one - 1]?.text ?? "") && isText(next[other - 1]?.text ?? "")
    if (inList && isText(from) !== isText(to)) {
      if (isText(from)) one += 1
      else other += 1
      continue
    }
    const change = {
      start: old[one]?.start,
      from,
      to: to.replace(mergedMark, ""),
      declares:
        /^(interface|type|struct|enum)$/.test(old[one - 1]?.text) &&
        old[one + 1]?.text !== ";",
    }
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
