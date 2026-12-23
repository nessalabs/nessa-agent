import { fieldsOf } from "../product-protocol/names.mjs"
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
      words.set(from, known)
    },
  }
}

function addPrefixes(methods, add) {
  const starts = new Map()
  for (const [from, to] of methods)
    for (let at = from.indexOf("."); at >= 0; at = from.indexOf(".", at + 1)) {
      const start = from.slice(0, at + 1)
      const target = to.startsWith(start) ? start : to.slice(0, to.indexOf(".") + 1)
      starts.set(start, (starts.get(start) ?? new Set()).add(target))
    }
  for (const [start, targets] of starts) add("prefix", start, [...targets], false)
}

export function wordsOfPlan(plan, elsewhere) {
  const { words, add } = wordList()
  const methods = [...plan.methods, ...plan.events].map(([from, { target }]) => [
    from,
    target,
  ])
  for (const [from, to] of methods) add("method", from, [to], !elsewhere.has(from))
  addPrefixes(methods, add)
  for (const [from, { target }] of plan.types) add("type", from, [target], false)
  for (const map of plan.fields.values())
    for (const [from, { target }] of map)
      if (from !== target)
        add("field", from, plan.everywhere.has(from) ? [target] : [target, from], false)
  for (const map of plan.values.values())
    for (const [from, to] of map) add("value", from, [to], false)
  return words
}

export function wordsOfTable(table, earlier, contract) {
  const { words, add } = wordList()
  const nameOf = (row) => row?.name ?? row
  const { $defs } = contract.schema
  const sections = [
    [
      "method",
      (from) => ({ ...from.methods, ...from.comingMethods, ...from.events }),
      [
        ...Object.keys(contract.manifest.methods),
        ...Object.keys(contract.manifest.events),
      ],
    ],
    ["type", (from) => from.types, Object.keys($defs)],
    [
      "field",
      (from) =>
        Object.fromEntries(
          Object.entries(from.fields).flatMap(([type, fields]) =>
            Object.entries(fields).map(([name, to]) => [`${type}.${name}`, to]),
          ),
        ),
      Object.values($defs).flatMap((definition) => [...fieldsOf(definition)]),
    ],
  ]
  for (const [kind, rows, present] of sections) {
    const used = new Set(present)
    const old = new Map()
    for (const [original, row] of Object.entries(rows(table)))
      for (const from of [
        kind === "field" ? original.slice(original.indexOf(".") + 1) : original,
        ...earlier.map((before) => nameOf(rows(before)[original])),
      ])
        if (from && !used.has(from)) {
          add(kind, from, [nameOf(row)], false)
          old.set(from, nameOf(row))
        }
    if (kind === "method")
      addPrefixes(
        [...old].filter(
          ([from]) =>
            !present.some((name) =>
              name.startsWith(from.slice(0, from.indexOf(".") + 1)),
            ),
        ),
        add,
      )
  }
  return words
}

const patterns = [
  {
    kinds: ["method"],
    pattern: /(?<![\w.])[a-z]\w*(?:\.[a-z]\w*)+(?!\w|\.\w)/gi,
  },
  {
    kinds: ["prefix"],
    pattern: /(?<![\w.])(?:[a-z]\w*\.)+(?=["'`$%{*\\])/gi,
  },
  {
    kinds: ["type", "field", "value"],
    pattern: /(?<=(["'`]))[A-Za-z]\w*(?=\\?\1)/g,
  },
  { kinds: ["type"], pattern: /\b[A-Z][a-z]\w*[A-Z]\w*\b/g },
  { kinds: ["field"], pattern: /(?<![\w$])[a-z][a-z0-9]*[A-Z]\w*/g },
]
const untypedCode = {
  kinds: ["type", "field"],
  pattern: /(?<![\w$])[A-Za-z]\w*(?![\w$])/g,
}
const isCode = (file) => /\.([cm]?tsx?|mjs|js|swift|py|rs|html)$/.test(file)

export function textMatches({ files, words, compiled = () => true, untyped = [] }) {
  const found = new Map()
  const add = (file, start, from, kind) => {
    const word = words.get(from)
    const place = `${file}:${start}`
    if (!word || found.has(place)) return
    const { targets, certain } = word
    const end = start + from.length
    found.set(place, { file, start, end, from, kind, targets: [...targets], certain })
  }
  for (const { file, start, from } of untyped) add(file, start, from, "untyped")
  for (const [file, source] of files) {
    const search = (text, { kinds, pattern }, kind) => {
      for (const { 0: from, index } of text.matchAll(pattern))
        if (kinds.includes(words.get(from)?.kind))
          add(file, index, from, kind ?? words.get(from).kind)
    }
    const text = wordsOnly(file, source)
    for (const each of patterns) search(text, each)
    if (isCode(file) && !compiled(file)) search(source, untypedCode, "code")
  }
  return [...found.values()]
}

const kinds = ["method", "prefix", "type", "field", "value", "code", "untyped"]
const keys = ["paths", "kinds", "words", "do", "to"]

export function decisionProblems(decisions) {
  return decisions
    .filter(
      (decision) =>
        typeof decision.paths !== "string" ||
        !["rename", "keep"].includes(decision.do) ||
        !Object.keys(decision).every((key) => keys.includes(key)) ||
        !(decision.kinds ?? []).every((kind) => kinds.includes(kind)) ||
        (decision.to !== undefined && decision.do !== "rename"),
    )
    .map((decision) => `not a decision: ${JSON.stringify(decision)}`)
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
    if (!rename || !match.targets.includes(to)) undecided.push(match)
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
