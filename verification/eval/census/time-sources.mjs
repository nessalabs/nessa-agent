#!/usr/bin/env node
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs"
import { dirname, join, relative, sep } from "node:path"
import { fileURLToPath } from "node:url"

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..")
const CLOCK_CRATE = "crates/nessa-timer"
const TOKIO_TIME = new Set([
  "timeout",
  "timeout_at",
  "interval",
  "interval_at",
  "sleep",
  "sleep_until",
  "Instant",
  "Sleep",
  "Interval",
  "Timeout",
  "error::Elapsed",
])
const TOKIO_TYPES = new Set(["Instant", "Sleep", "Interval", "Timeout", "error::Elapsed"])
const SKIPPED_DIRS = new Set([
  "tests",
  "benches",
  "examples",
  "target",
  "node_modules",
  ".git",
])

function walk(dir, keep, found = []) {
  if (!existsSync(dir)) return found
  for (const entry of readdirSync(dir)) {
    const path = join(dir, entry)
    const stat = statSync(path)
    if (stat.isDirectory()) {
      if (!SKIPPED_DIRS.has(entry)) walk(path, keep, found)
    } else if (keep(path)) {
      found.push(path)
    }
  }
  return found
}

function lex(src) {
  const code = src.split("")
  const strings = src.replace(/[^\n]/g, " ").split("")
  let at = 0
  const blank = (from, to, keepInStrings) => {
    for (let i = from; i < to; i++) {
      if (src[i] === "\n") continue
      if (keepInStrings) strings[i] = src[i]
      code[i] = " "
    }
  }
  while (at < src.length) {
    const rest = src.slice(at, at + 3)
    if (rest.startsWith("//")) {
      const end = src.indexOf("\n", at)
      const stop = end < 0 ? src.length : end
      blank(at, stop, false)
      at = stop
    } else if (rest.startsWith("/*")) {
      let depth = 0
      let i = at
      while (i < src.length) {
        if (src.startsWith("/*", i)) {
          depth++
          i += 2
        } else if (src.startsWith("*/", i)) {
          depth--
          i += 2
          if (depth === 0) break
        } else i++
      }
      blank(at, i, false)
      at = i
    } else if (
      /^b?r#*"/.test(src.slice(at, at + 40)) &&
      !/[A-Za-z0-9_]/.test(src[at - 1] ?? "")
    ) {
      const open = src.slice(at).match(/^b?r(#*)"/)
      const close = `"${open[1]}`
      const end = src.indexOf(close, at + open[0].length)
      const stop = end < 0 ? src.length : end + close.length
      blank(at, stop, true)
      at = stop
    } else if (
      src[at] === '"' ||
      (src[at] === "b" && src[at + 1] === '"' && !/[A-Za-z0-9_]/.test(src[at - 1] ?? ""))
    ) {
      let i = src.indexOf('"', at) + 1
      while (i < src.length && src[i] !== '"') i += src[i] === "\\" ? 2 : 1
      blank(at, i + 1, true)
      at = i + 1
    } else if (src[at] === "'") {
      const char = src
        .slice(at)
        .match(/^'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^\\'])'/)
      if (char) {
        blank(at, at + char[0].length, false)
        at += char[0].length
      } else {
        at++
      }
    } else {
      at++
    }
  }
  return { code: code.join(""), strings: strings.join("") }
}

function blankTestItems(code) {
  const chars = code.split("")
  const testModules = []
  const attribute = /#\[cfg\((?:test|kani|all\((?:test|kani)\b[^\]]*\))\)\]/g
  let match
  while ((match = attribute.exec(code))) {
    let i = match.index + match[0].length
    const head = code
      .slice(i, i + 200)
      .match(/^\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z0-9_]+)\s*;/)
    if (head) testModules.push(head[1])
    let depth = 0
    let end = code.length
    for (; i < code.length; i++) {
      const c = code[i]
      if (c === "{") depth++
      else if (c === "}") {
        depth--
        if (depth === 0) {
          end = i + 1
          break
        }
      } else if (c === ";" && depth === 0) {
        end = i + 1
        break
      }
    }
    for (let j = match.index; j < end; j++) if (chars[j] !== "\n") chars[j] = " "
    attribute.lastIndex = end
  }
  return { code: chars.join(""), testModules }
}

function moduleDir(file) {
  const base = file.split(sep).pop()
  return ["mod.rs", "lib.rs", "main.rs"].includes(base)
    ? dirname(file)
    : file.slice(0, -3)
}

function useTrees(code) {
  const imports = []
  const statement = /\buse\s+([^;]+);/g
  let match
  while ((match = statement.exec(code))) {
    const text = match[1].replace(/\s+as\s+/g, "@as@").replace(/\s+/g, "")
    for (const [path, local] of flatten(text, []))
      imports.push({ path, local, index: match.index })
  }
  return imports
}

function flatten(tree, prefix) {
  const found = []
  let depth = 0
  let start = 0
  const parts = []
  for (let i = 0; i <= tree.length; i++) {
    const c = tree[i]
    if (c === "{") depth++
    else if (c === "}") depth--
    else if ((c === "," && depth === 0) || i === tree.length) {
      parts.push(tree.slice(start, i))
      start = i + 1
    }
  }
  for (const part of parts) {
    if (!part) continue
    const brace = part.indexOf("{")
    if (brace >= 0) {
      const head = part.slice(0, brace).replace(/::$/, "")
      const inner = part.slice(brace + 1, part.lastIndexOf("}"))
      found.push(...flatten(inner, [...prefix, ...(head ? head.split("::") : [])]))
      continue
    }
    const [path, alias = null] = part.split("@as@")
    const segments = [...prefix, ...path.split("::")]
    if (segments.at(-1) === "self") segments.pop()
    if (segments.at(-1) === "*") continue
    found.push([segments.join("::"), alias ?? segments.at(-1)])
  }
  return found
}

function lineOf(text, index) {
  let line = 1
  for (let i = 0; i < index; i++) if (text.charCodeAt(i) === 10) line++
  return line
}

function scanRust(file, src) {
  const findings = []
  const lexed = lex(src)
  const { code, testModules } = blankTestItems(lexed.code)
  const strings = lexed.strings
  const lines = src.split("\n")
  const seen = new Set()
  const add = (index, kind) => {
    const line = lineOf(code, index)
    if (seen.has(`${line} ${kind}`)) return
    seen.add(`${line} ${kind}`)
    findings.push({
      file: relative(ROOT, file),
      line,
      kind,
      text: lines[line - 1].trim(),
    })
  }
  const imports = useTrees(code)
  const useSpans = []
  const useStatement = /\buse\s+[^;]+;/g
  let match
  while ((match = useStatement.exec(code)))
    useSpans.push([match.index, match.index + match[0].length])
  const inUse = (index) => useSpans.some(([from, to]) => index >= from && index < to)
  const timeModules = new Set()
  const timeNames = new Map()
  const threadSleep = new Set()
  for (const { path, local, index } of imports) {
    if (path === "tokio::time") timeModules.add(local)
    const name = path.startsWith("tokio::time::")
      ? path.slice("tokio::time::".length)
      : null
    if (name && TOKIO_TIME.has(name)) {
      timeNames.set(local, name)
      if (TOKIO_TYPES.has(name)) add(index, `tokio::time::${name}`)
    }
    if (path === "std::thread::sleep") threadSleep.add(local)
  }
  const full =
    /\btokio::time::(timeout_at|timeout|interval_at|interval|sleep_until|sleep|Instant|Sleep|Interval|Timeout|error::Elapsed)\b/g
  while ((match = full.exec(code)))
    if (!inUse(match.index)) add(match.index, `tokio::time::${match[1]}`)
  for (const module of timeModules) {
    const viaModule = new RegExp(
      `(?<![:\\w])${module}::(timeout_at|timeout|interval_at|interval|sleep_until|sleep|Instant|Sleep|Interval|Timeout|error::Elapsed)\\b`,
      "g",
    )
    while ((match = viaModule.exec(code)))
      if (!inUse(match.index)) add(match.index, `tokio::time::${match[1]}`)
  }
  for (const [local, name] of timeNames) {
    if (TOKIO_TYPES.has(name)) continue
    const bare = new RegExp(`(?<![:.\\w]|fn\\s)\\b${local}\\s*\\(`, "g")
    while ((match = bare.exec(code)))
      if (!inUse(match.index)) add(match.index, `tokio::time::${name}`)
  }
  const direct = [
    [/\bInstant::now\s*\(/g, "Instant::now"],
    [/\bSystemTime::now\s*\(/g, "SystemTime::now"],
    [/\.elapsed\s*\(\s*\)/g, "elapsed"],
    [/\b(?:Utc|Local)::now\s*\(/g, "chrono now"],
    [/\bOffsetDateTime::now_(?:utc|local)\s*\(/g, "time now"],
    [/\bthread::sleep\s*\(/g, "std::thread::sleep"],
    [/\bUnixTime::now\s*\(/g, "certificate time"],
    [/\b(?:not_after|not_before)\b/g, "certificate validity"],
    [/\b[a-z][a-z0-9_]*\s*:\s*(?:[\w]+::)*UnixTime\b/g, "certificate validity"],
  ]
  for (const [pattern, kind] of direct) {
    while ((match = pattern.exec(code))) if (!inUse(match.index)) add(match.index, kind)
  }
  for (const local of threadSleep) {
    const bare = new RegExp(`(?<![:.\\w])${local}\\s*\\(`, "g")
    while ((match = bare.exec(code)))
      if (!inUse(match.index)) add(match.index, "std::thread::sleep")
  }
  const allow = /#!?\[(?:allow|expect)\([^\]]*clippy::disallowed_methods[^\]]*\)\]/g
  while ((match = allow.exec(code))) add(match.index, "allow disallowed_methods")
  const sql =
    /\b(?:clock_timestamp|now)\s*\(\s*\)|\b(?:unixepoch|julianday)\s*\(|\b(?:current_timestamp|localtimestamp)\b|\b(?:statement|transaction)_timestamp\s*\(|'now'/gi
  while ((match = sql.exec(strings))) add(match.index, "sql time")
  return { findings, testModules }
}

function scanSql(file, src) {
  const findings = []
  src.split("\n").forEach((text, index) => {
    const code = text.replace(/--.*$/, "")
    if (
      /\b(?:clock_timestamp|now)\s*\(\s*\)|\b(?:unixepoch|julianday)\s*\(|\b(?:current_timestamp|localtimestamp)\b|\b(?:statement|transaction)_timestamp\s*\(|'now'/i.test(
        code,
      )
    ) {
      findings.push({
        file: relative(ROOT, file),
        line: index + 1,
        kind: "sql time",
        text: text.trim(),
      })
    }
  })
  return findings
}

function members() {
  const manifest = readFileSync(join(ROOT, "Cargo.toml"), "utf8")
  const block = manifest.match(/^\[workspace\][^[]*?members\s*=\s*\[([^\]]*)\]/ms)
  return [...block[1].matchAll(/"([^"]+)"/g)].map((m) => m[1])
}

function crateName(member) {
  const manifest = readFileSync(join(ROOT, member, "Cargo.toml"), "utf8")
  return manifest.match(/^\[package\][^[]*?^name\s*=\s*"([^"]+)"/ms)[1]
}

function scanCrate(member) {
  if (member === CLOCK_CRATE) return []
  const dir = join(ROOT, member)
  const rust = walk(dir, (path) => path.endsWith(".rs"))
  const skipped = new Set()
  const results = new Map()
  for (const file of rust) {
    const { findings, testModules } = scanRust(file, readFileSync(file, "utf8"))
    results.set(file, findings)
    for (const name of testModules) {
      skipped.add(join(moduleDir(file), `${name}.rs`))
      skipped.add(join(moduleDir(file), name) + sep)
    }
  }
  const isSkipped = (file) =>
    [...skipped].some((path) =>
      path.endsWith(sep) ? file.startsWith(path) : file === path,
    )
  const findings = []
  for (const [file, found] of results) if (!isSkipped(file)) findings.push(...found)
  for (const file of walk(dir, (path) => path.endsWith(".sql"))) {
    findings.push(...scanSql(file, readFileSync(file, "utf8")))
  }
  findings.sort((a, b) => a.file.localeCompare(b.file) || a.line - b.line)
  return findings
}

function scanScripts(area) {
  const patterns = {
    "Date.now()": /\bDate\.now\(\)/g,
    "performance.now()": /\bperformance\.now\(\)/g,
    "setTimeout(": /\bsetTimeout\(/g,
  }
  const files = walk(join(ROOT, area), (path) => /\.(?:[cm]?[jt]sx?)$/.test(path))
  const counts = { production: {}, test: {} }
  for (const key of Object.keys(patterns)) {
    counts.production[key] = 0
    counts.test[key] = 0
  }
  for (const file of files) {
    const src = readFileSync(file, "utf8")
    const bucket = /\.(?:test|spec|stories)\.|[\\/](?:__tests__|test|tests)[\\/]/.test(
      file,
    )
      ? "test"
      : "production"
    for (const [key, pattern] of Object.entries(patterns))
      counts[bucket][key] += (src.match(pattern) ?? []).length
  }
  return { area, files: files.length, ...counts }
}

const crates = members()
  .map((member) => ({ crate: crateName(member), member, findings: scanCrate(member) }))
  .sort((a, b) => b.findings.length - a.findings.length || a.crate.localeCompare(b.crate))
const scripts = ["src", "verification"].map(scanScripts)
const clean = crates
  .filter((entry) => entry.findings.length === 0)
  .map((entry) => entry.crate)
  .sort()
const kinds = (findings) =>
  findings.reduce((by, { kind }) => ({ ...by, [kind]: (by[kind] ?? 0) + 1 }), {})
const report = {
  total: crates.reduce((sum, entry) => sum + entry.findings.length, 0),
  byKind: kinds(crates.flatMap((entry) => entry.findings)),
  clean,
  allowEscapes: crates.flatMap((entry) =>
    entry.findings.filter((f) => f.kind === "allow disallowed_methods"),
  ),
  crates: crates.map((entry) => ({
    ...entry,
    count: entry.findings.length,
    byKind: kinds(entry.findings),
  })),
  scripts,
}

const mode = process.argv[2]
if (mode === "--json") {
  process.stdout.write(`${JSON.stringify(report, null, 2)}\n`)
} else if (mode === "--markdown") {
  const columns = Object.keys(report.byKind).sort()
  const out = [
    `| Crate | Total | ${columns.join(" | ")} |`,
    `|---|---:|${columns.map(() => "---:").join("|")}|`,
  ]
  for (const entry of report.crates) {
    if (entry.count === 0) continue
    out.push(
      `| ${entry.crate} | ${entry.count} | ${columns.map((kind) => entry.byKind[kind] ?? 0).join(" | ")} |`,
    )
  }
  out.push(
    `| **all** | **${report.total}** | ${columns.map((kind) => report.byKind[kind]).join(" | ")} |`,
    "",
  )
  out.push(`Clean: ${clean.join(", ") || "none"}`, "")
  out.push(
    "| Area | Kind | Date.now() | performance.now() | setTimeout( |",
    "|---|---|---:|---:|---:|",
  )
  for (const area of scripts) {
    for (const bucket of ["production", "test"]) {
      const counts = area[bucket]
      out.push(
        `| ${area.area} | ${bucket} | ${counts["Date.now()"]} | ${counts["performance.now()"]} | ${counts["setTimeout("]} |`,
      )
    }
  }
  process.stdout.write(`${out.join("\n")}\n`)
} else {
  for (const entry of report.crates) {
    if (entry.count === 0) continue
    process.stdout.write(`${entry.crate} (${entry.count})\n`)
    for (const f of entry.findings)
      process.stdout.write(`  ${f.file}:${f.line}  ${f.kind}  ${f.text}\n`)
  }
  process.stdout.write(`total ${report.total}\nclean ${clean.join(" ")}\n`)
  for (const area of scripts)
    process.stdout.write(
      `${area.area}: ${JSON.stringify({ production: area.production, test: area.test })}\n`,
    )
}
