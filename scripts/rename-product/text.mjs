import { matchesGlob } from "node:path"
import { wordsOnly } from "./words.mjs"

function wordList() {
  const words = new Map()
  return {
    words,
    add(kind, from, targets, certain) {
      if (targets.every((to) => to === from)) return
      const known = words.get(from) ?? { kind, targets: new Set(), certain }
      for (const to of targets) known.targets.add(to)
      known.certain &&= certain
      words.set(from, known)
    },
  }
}

export function wordsOfPlan(plan, elsewhere) {
  const { words, add } = wordList()
  for (const map of [plan.methods, plan.events])
    for (const [from, { target }] of map)
      add("method", from, [target], !elsewhere.has(from))
  for (const [from, { target }] of plan.types) add("type", from, [target], false)
  for (const map of plan.fields.values())
    for (const [from, { target }] of map)
      if (from !== target)
        add("field", from, plan.everywhere.has(from) ? [target] : [target, from], false)
  for (const map of plan.values.values())
    for (const [from, to] of map) add("value", from, [to], false)
  return words
}

export function wordsOfTable(table, earlier, elsewhere) {
  const { words, add } = wordList()
  const sections = {
    method: (from) => ({ ...from.methods, ...from.comingMethods, ...from.events }),
    type: (from) => from.types,
  }
  const nameOf = (row) => row?.name ?? row
  for (const [kind, rows] of Object.entries(sections)) {
    const now = rows(table)
    const used = new Set(Object.values(now).map(nameOf))
    for (const [original, row] of Object.entries(now))
      for (const from of [original, ...earlier.map((old) => nameOf(rows(old)[original]))])
        if (from && !used.has(from) && !elsewhere.has(from))
          add(kind, from, [nameOf(row)], false)
  }
  return words
}

const patterns = [
  {
    kinds: ["method"],
    pattern: /(?<![\w.])[a-z]\w*(?:\.[a-z]\w*)+(?![\w(]|\.\w)/gi,
  },
  {
    kinds: ["type", "field", "value"],
    pattern: /(?<=(["'`]))[A-Za-z]\w*(?=\\?\1)/g,
  },
  { kinds: ["type"], pattern: /\b[A-Z][a-z]\w*[A-Z]\w*\b/g },
]
const untypedCode = {
  kinds: ["type", "field"],
  pattern: /(?<![\w$])[A-Za-z]\w*(?![\w$])/g,
}
const isCode = (file) => /\.(tsx?|mjs|js|swift|py|rs)$/.test(file)

export function textMatches({ files, words, compiled = () => true }) {
  const found = new Map()
  for (const [file, source] of files) {
    const search = (text, { kinds, pattern }, inCode) => {
      for (const { 0: from, index: start } of text.matchAll(pattern)) {
        const word = words.get(from)
        const place = `${file}:${start}`
        if (!word || !kinds.includes(word.kind) || found.has(place)) continue
        found.set(place, {
          file,
          start,
          end: start + from.length,
          from,
          kind: inCode ? "code" : word.kind,
          targets: [...word.targets],
          certain: word.certain,
        })
      }
    }
    const text = wordsOnly(file, source)
    for (const each of patterns) search(text, each, false)
    if (isCode(file) && !compiled(file)) search(source, untypedCode, true)
  }
  return [...found.values()]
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
