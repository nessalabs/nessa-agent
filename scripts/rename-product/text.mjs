import { matchesGlob } from "node:path"
import { fieldsOf } from "../product-protocol/names.mjs"
import { wordsOnly } from "./words.mjs"

export const isDistinct = (word) => /[._/]|[a-z0-9][A-Z]/.test(word)

function collect(entries, elsewhere = new Set()) {
  const words = new Map()
  for (const [kind, from, ...targets] of entries) {
    if (targets.every((to) => to === from)) continue
    const known = words.get(from) ?? { kind, targets: new Set() }
    for (const to of targets) known.targets.add(to)
    words.set(from, known)
  }
  for (const [from, word] of words)
    word.certain = word.kind === "method" && !elsewhere.has(from)
  return words
}

function prefixesOf(methods) {
  const starts = new Map()
  for (const [from, to] of methods)
    for (let at = from.indexOf("."); at >= 0; at = from.indexOf(".", at + 1)) {
      const start = from.slice(0, at + 1)
      const target = to.startsWith(start) ? start : to.slice(0, to.indexOf(".") + 1)
      starts.set(start, (starts.get(start) ?? new Set()).add(target))
    }
  return [...starts].map(([start, targets]) => ["prefix", start, ...targets])
}

export function wordsOfPlan(plan, elsewhere) {
  const targets = (map) => [...map].map(([from, { target }]) => [from, target])
  const methods = [...targets(plan.methods), ...targets(plan.events), ...plan.undeclared]
  return collect(
    [
      ...methods.map((pair) => ["method", ...pair]),
      ...prefixesOf(methods),
      ...Object.entries(plan.path ?? {}).map((pair) => ["path", ...pair]),
      ...targets(plan.types).map((pair) => ["type", ...pair]),
      ...[...plan.fields.values()]
        .flatMap(targets)
        .filter(([from, to]) => from !== to)
        .map(([from, to]) =>
          plan.everywhere.has(from) ? ["field", from, to] : ["field", from, to, from],
        ),
      ...[...plan.values.values()].flatMap((map) =>
        [...map].map((pair) => ["value", ...pair]),
      ),
    ],
    elsewhere,
  )
}

const nameOf = (row) => row?.name ?? row
const flat = (rows) =>
  Object.fromEntries(
    Object.entries(rows ?? {}).flatMap(([place, names]) =>
      Object.entries(names).map(([name, to]) => [`${place} ${name}`, to]),
    ),
  )

function valuesIn(definition) {
  const found = []
  const visit = (node) => {
    if (Array.isArray(node)) node.forEach(visit)
    else if (node && typeof node === "object")
      for (const [key, part] of Object.entries(node))
        if (key === "enum") found.push(...part)
        else if (key === "const") found.push(part)
        else visit(part)
  }
  visit(definition)
  return found
}

export function wordsOfTable(table, earlier, contract) {
  const { manifest, schema } = contract
  const definitions = Object.values(schema.$defs)
  const methodRows = (from) => ({
    ...from.methods,
    ...from.comingMethods,
    ...from.events,
    ...from.undeclaredEvents,
  })
  const present = [...Object.keys(manifest.methods), ...Object.keys(manifest.events)]
  const sections = [
    ["method", methodRows, present],
    ["path", (from) => from.connection, [manifest.path]],
    ["type", (from) => from.types, Object.keys(schema.$defs)],
    ["field", (from) => flat(from.fields), definitions.flatMap((d) => [...fieldsOf(d)])],
    ["value", (from) => flat(from.values), definitions.flatMap(valuesIn)],
    ["value", (from) => flat(from.errors), definitions.flatMap(valuesIn)],
  ]
  const old = sections.flatMap(([kind, rowsOf, names]) => {
    const used = new Set(names)
    return Object.entries(rowsOf(table) ?? {}).flatMap(([original, row]) =>
      [
        original.slice(original.indexOf(" ") + 1),
        ...earlier.map((before) => nameOf(rowsOf(before)?.[original])),
      ]
        .filter((from) => from && !used.has(from))
        .map((from) => [kind, from, nameOf(row)]),
    )
  })
  const starts = prefixesOf(
    old.filter(([kind]) => kind === "method").map(([, from, to]) => [from, to]),
  ).filter(([, start]) => !present.some((name) => name.startsWith(start)))
  return collect([...old, ...starts])
}

const isCode = (file) => /\.([cm]?tsx?|mjs|js|swift|py|rs|html)$/.test(file)

const names = /(?<!\w)[A-Za-z]\w*(?:\.[A-Za-z]\w*)*/g
const paths = /(?<![\w/.])(?:\/[A-Za-z]\w*)+(?![\w/])/g
const inQuotes = (text, start, end) =>
  /["'`]/.test(text[start - 1] ?? "") &&
  (text[end] === text[start - 1] || text.slice(end, end + 2) === `\\${text[start - 1]}`)

function* namesIn(text, words, everyWord) {
  for (const { 0: run, index } of text.matchAll(names)) {
    const ends = []
    for (let at = run.indexOf("."); at >= 0; at = run.indexOf(".", at + 1)) ends.push(at)
    ends.push(run.length)
    let start = 0
    while (start < run.length) {
      const end = ends.findLast(
        (each) => each > start && words.has(run.slice(start, each)),
      )
      const from = run.slice(start, end)
      const at = index + start
      if (
        end !== undefined &&
        (isDistinct(from) || everyWord || inQuotes(text, at, at + from.length))
      )
        yield { at, from, whole: inQuotes(text, at, at + from.length) }
      start = (end ?? ends.find((each) => each > start)) + 1
    }
    const prefix = `${run}.`
    if (words.has(prefix) && /^\.["'`$%{*\\]/.test(text.slice(index + run.length)))
      yield { at: index, from: prefix, whole: false }
  }
  for (const { 0: from, index: at } of text.matchAll(paths))
    if (words.get(from)?.kind === "path") yield { at, from, whole: false }
}

export function textMatches({ files, words, compiled = () => true, properties = [] }) {
  const found = new Map()
  const add = (file, start, from, kind, whole) => {
    const word = words.get(from)
    const place = `${file}:${start}`
    if (!word || found.has(place)) return
    const { targets, certain } = word
    found.set(place, {
      file,
      start,
      end: start + from.length,
      from,
      kind: kind ?? word.kind,
      targets: [...targets],
      certain: certain && whole,
    })
  }
  const wanted = new Set(files.map(([file]) => file))
  for (const { file, start, from, kind } of properties)
    if (wanted.has(file)) add(file, start, from, kind)
  for (const [file, source] of files) {
    const text = wordsOnly(file, source)
    for (const { at, from, whole } of namesIn(text, words))
      add(file, at, from, undefined, whole)
    if (isCode(file) && !compiled(file))
      for (const { at, from } of namesIn(source, words, true))
        if (words.get(from).kind !== "method") add(file, at, from, "code")
  }
  return [...found.values()]
}

const kinds = [
  "method",
  "prefix",
  "path",
  "type",
  "field",
  "value",
  "code",
  "copy",
  "untyped",
]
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
