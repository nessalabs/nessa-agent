import { matchesGlob } from "node:path"
import { tokenPatterns } from "./align.mjs"

function wordsToFind(plan, permissions) {
  const words = new Map()
  const add = (kind, from, to, certain) => {
    if (from === to) return
    const known = words.get(from)
    if (!known) words.set(from, { kind, targets: new Set([to]), certain })
    else {
      known.targets.add(to)
      known.certain &&= certain
    }
  }
  for (const map of [plan.methods, plan.events])
    for (const [from, { target }] of map)
      add("method", from, target, !permissions.has(from))
  for (const [from, { target }] of plan.types) add("type", from, target, false)
  for (const map of plan.fields.values())
    for (const [from, { target }] of map) add("field", from, target, false)
  for (const map of plan.values.values())
    for (const [from, to] of map) add("value", from, to, false)
  return words
}

function withoutCode(file, text) {
  const language = file.endsWith(".rs")
    ? "rust"
    : /\.(tsx?|mjs|js)$/.test(file) && "typescript"
  if (!language) return text
  const blank = (part) => part.replace(/[^\n]/g, " ")
  let result = ""
  let at = 0
  for (const { 0: token, index } of text.matchAll(tokenPatterns[language])) {
    if (!/^(\/\/|\/\*|["'`]|r#"|b")/.test(token)) continue
    result += blank(text.slice(at, index))
    result += token.startsWith("`") ? token.replace(/\$\{[^}]*\}/g, blank) : token
    at = index + token.length
  }
  return result + blank(text.slice(at))
}

export function textMatches({ files, plan, permissions }) {
  const words = wordsToFind(plan, permissions)
  const found = []
  for (const [file, source] of files) {
    const text = withoutCode(file, source)
    const add = (start, from) => {
      const word = words.get(from)
      if (!word) return
      const targets = [...word.targets]
      found.push({ file, start, end: start + from.length, from, ...word, targets })
    }
    for (const match of text.matchAll(
      /(?<![\w.])[a-z][\w]*(?:\.[a-z]\w*)+(?![\w(]|\.\w)/gi,
    ))
      if (words.get(match[0])?.kind === "method") add(match.index, match[0])
    for (const match of text.matchAll(/(?<=(["'`]))[A-Za-z]\w*(?=\1)/g))
      if (words.get(match[0])?.kind !== "type") add(match.index, match[0])
    for (const match of text.matchAll(/\b[A-Z][a-z]\w*[A-Z]\w*\b/g))
      if (words.get(match[0])?.kind === "type") add(match.index, match[0])
  }
  return found
}

const decides = (decision, match) =>
  matchesGlob(match.file, decision.paths) &&
  (!decision.kinds || decision.kinds.includes(match.kind)) &&
  (!decision.words || decision.words.includes(match.from))

export function decideText({ matches, decisions, taken }) {
  const edits = []
  const undecided = []
  const used = new Set()
  for (const match of matches) {
    if (taken.has(`${match.file}:${match.start}`)) continue
    const decision = decisions.find((each) => decides(each, match))
    if (decision) used.add(decision)
    const to = decision?.to ?? (match.targets.length === 1 ? match.targets[0] : undefined)
    const rename = decision ? decision.do === "rename" : match.certain
    if (!rename && decision) continue
    if (!rename || to === undefined) undecided.push(match)
    else
      edits.push({
        file: match.file,
        start: match.start,
        end: match.end,
        from: match.from,
        to,
      })
  }
  const stale = decisions.filter((decision) => !used.has(decision))
  return { edits, undecided, stale }
}
