#!/usr/bin/env node
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs"
import { dirname, join, relative, sep } from "node:path"
import { fileURLToPath } from "node:url"

import { workspaceMembers } from "../../../scripts/rust-packages.mjs"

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

const RAW_STRING = /b?r(#*)"/y
const CHAR_LITERAL = /'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^\\'])'/y

const isIdentChar = (code) =>
  (code >= 65 && code <= 90) ||
  (code >= 97 && code <= 122) ||
  (code >= 48 && code <= 57) ||
  code === 95

function blankNewlinesKept(src, from, to) {
  const slice = src.slice(from, to)
  return slice.includes("\n") ? slice.replace(/[^\n]/g, " ") : " ".repeat(to - from)
}

function walk(dir, keep, found = []) {
  if (!existsSync(dir)) return found
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name)
    const isDir = entry.isSymbolicLink()
      ? statSync(path).isDirectory()
      : entry.isDirectory()
    if (isDir) {
      if (!SKIPPED_DIRS.has(entry.name)) walk(path, keep, found)
    } else if (keep(path)) {
      found.push(path)
    }
  }
  return found
}

function lex(src) {
  const len = src.length
  const codeParts = []
  let codeCopyFrom = 0
  const strParts = []
  let strCopyFrom = 0
  const blank = (from, to, keepInStrings) => {
    if (from > codeCopyFrom) codeParts.push(src.slice(codeCopyFrom, from))
    codeParts.push(blankNewlinesKept(src, from, to))
    codeCopyFrom = to
    if (keepInStrings) {
      if (from > strCopyFrom) strParts.push(blankNewlinesKept(src, strCopyFrom, from))
      strParts.push(src.slice(from, to))
      strCopyFrom = to
    }
  }
  let at = 0
  while (at < len) {
    const ch = src.charCodeAt(at)
    if (ch === 47) {
      const next = src.charCodeAt(at + 1)
      if (next === 47) {
        const end = src.indexOf("\n", at + 2)
        const stop = end < 0 ? len : end
        blank(at, stop, false)
        at = stop
        continue
      }
      if (next === 42) {
        let depth = 1
        let i = at + 2
        while (i < len && depth > 0) {
          const c = src.charCodeAt(i)
          if (c === 47 && src.charCodeAt(i + 1) === 42) {
            depth++
            i += 2
          } else if (c === 42 && src.charCodeAt(i + 1) === 47) {
            depth--
            i += 2
          } else i++
        }
        blank(at, i, false)
        at = i
        continue
      }
      at++
      continue
    }
    if (
      (ch === 114 || (ch === 98 && src.charCodeAt(at + 1) === 114)) &&
      (at === 0 || !isIdentChar(src.charCodeAt(at - 1)))
    ) {
      RAW_STRING.lastIndex = at
      const open = RAW_STRING.exec(src)
      if (open) {
        const close = `"${open[1]}`
        const end = src.indexOf(close, at + open[0].length)
        const stop = end < 0 ? len : end + close.length
        blank(at, stop, true)
        at = stop
        continue
      }
    }
    if (
      ch === 34 ||
      (ch === 98 &&
        src.charCodeAt(at + 1) === 34 &&
        (at === 0 || !isIdentChar(src.charCodeAt(at - 1))))
    ) {
      let i = ch === 98 ? at + 2 : at + 1
      while (i < len && src.charCodeAt(i) !== 34) i += src.charCodeAt(i) === 92 ? 2 : 1
      const stop = Math.min(len, i + 1)
      blank(at, stop, true)
      at = stop
      continue
    }
    if (ch === 39) {
      CHAR_LITERAL.lastIndex = at
      const char = CHAR_LITERAL.exec(src)
      if (char) {
        blank(at, at + char[0].length, false)
        at += char[0].length
        continue
      }
    }
    at++
  }
  let code
  if (codeParts.length === 0) code = src
  else {
    if (codeCopyFrom < len) codeParts.push(src.slice(codeCopyFrom))
    code = codeParts.join("")
  }
  let strings
  if (strParts.length === 0) strings = blankNewlinesKept(src, 0, len)
  else {
    if (strCopyFrom < len) strParts.push(blankNewlinesKept(src, strCopyFrom, len))
    strings = strParts.join("")
  }
  return { code, strings }
}

function blankTestItems(code) {
  if (!code.includes("#[cfg(")) return { code, testModules: [] }
  const parts = []
  let copyFrom = 0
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
      const c = code.charCodeAt(i)
      if (c === 123) depth++
      else if (c === 125) {
        depth--
        if (depth === 0) {
          end = i + 1
          break
        }
      } else if (c === 59 && depth === 0) {
        end = i + 1
        break
      }
    }
    if (match.index > copyFrom) parts.push(code.slice(copyFrom, match.index))
    parts.push(blankNewlinesKept(code, match.index, end))
    copyFrom = end
    attribute.lastIndex = end
  }
  if (parts.length === 0) return { code, testModules }
  if (copyFrom < code.length) parts.push(code.slice(copyFrom))
  return { code: parts.join(""), testModules }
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
    /(?<!\bDate\.)\b(?:clock_timestamp|now)\s*\(\s*\)|\b(?:unixepoch|julianday)\s*\(|\b(?:current_timestamp|localtimestamp)\b|\b(?:statement|transaction)_timestamp\s*\(|'now'/gi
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

const crates = workspaceMembers(ROOT)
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
