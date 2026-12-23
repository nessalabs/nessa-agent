#!/usr/bin/env node
import { spawn } from "node:child_process"
import { existsSync } from "node:fs"
import { mkdtemp, readdir, readFile, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { basename, dirname, join, resolve } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

const USAGE =
  "node scripts/state-docs/tla-trace.mjs --spec <path> --config <path> [--seed <int>] [--depth <int>] [--traces <int>] [--out <path>] [--install]"

function isIdentStart(ch) {
  return (ch >= "a" && ch <= "z") || (ch >= "A" && ch <= "Z") || ch === "_"
}

function isIdentPart(ch) {
  return isIdentStart(ch) || (ch >= "0" && ch <= "9")
}

function defineOwnField(target, key, value) {
  Object.defineProperty(target, key, {
    value,
    enumerable: true,
    writable: true,
    configurable: true,
  })
}

function parseStrictInt(raw, flag) {
  if (!/^-?\d+$/.test(raw)) {
    throw new Error(`Invalid integer for ${flag}: ${raw}`)
  }
  const value = Number.parseInt(raw, 10)
  if (!Number.isSafeInteger(value)) {
    throw new Error(`Out-of-range integer for ${flag}: ${raw}`)
  }
  return value
}

function tokenizeTla(input) {
  const tokens = []
  let index = 0
  while (index < input.length) {
    const ch = input[index]
    if (ch === " " || ch === "\t" || ch === "\r" || ch === "\n") {
      index += 1
      continue
    }
    if (ch === "\\" && input[index + 1] === "*") {
      while (index < input.length && input[index] !== "\n") index += 1
      continue
    }
    if (ch === "(" && input[index + 1] === "*") {
      index += 2
      while (
        index + 1 < input.length &&
        !(input[index] === "*" && input[index + 1] === ")")
      ) {
        index += 1
      }
      index += 2
      continue
    }
    const three = input.slice(index, index + 3)
    if (three === "|->") {
      tokens.push({ kind: "op", value: three })
      index += 3
      continue
    }
    const two = input.slice(index, index + 2)
    if (
      two === "<<" ||
      two === ">>" ||
      two === ":>" ||
      two === "@@" ||
      two === "/\\" ||
      two === "==" ||
      two === ".."
    ) {
      tokens.push({ kind: "op", value: two })
      index += 2
      continue
    }
    if (
      ch === "{" ||
      ch === "}" ||
      ch === "[" ||
      ch === "]" ||
      ch === "(" ||
      ch === ")" ||
      ch === "," ||
      ch === "="
    ) {
      tokens.push({ kind: "punct", value: ch })
      index += 1
      continue
    }
    if (ch === '"') {
      let value = ""
      index += 1
      while (index < input.length && input[index] !== '"') {
        if (input[index] === "\\") {
          index += 1
          if (index >= input.length)
            throw new Error("Unterminated string escape in TLA+ value")
          const esc = input[index]
          if (esc === "n") value += "\n"
          else if (esc === "t") value += "\t"
          else if (esc === "r") value += "\r"
          else value += esc
          index += 1
        } else {
          value += input[index]
          index += 1
        }
      }
      if (index >= input.length)
        throw new Error("Unterminated string literal in TLA+ value")
      index += 1
      tokens.push({ kind: "string", value })
      continue
    }
    if (
      (ch >= "0" && ch <= "9") ||
      (ch === "-" &&
        index + 1 < input.length &&
        input[index + 1] >= "0" &&
        input[index + 1] <= "9")
    ) {
      let end = index + 1
      while (end < input.length && input[end] >= "0" && input[end] <= "9") end += 1
      tokens.push({ kind: "number", value: Number.parseInt(input.slice(index, end), 10) })
      index = end
      continue
    }
    if (isIdentStart(ch)) {
      let end = index + 1
      while (end < input.length && isIdentPart(input[end])) end += 1
      tokens.push({ kind: "ident", value: input.slice(index, end) })
      index = end
      continue
    }
    throw new Error(
      `Unexpected character ${JSON.stringify(ch)} at offset ${index} in TLA+ value`,
    )
  }
  return tokens
}

function functionKeyString(key) {
  if (typeof key === "string" || typeof key === "number" || typeof key === "boolean") {
    return String(key)
  }
  throw new Error(
    `Unsupported non-primitive function key in TLA+ value: ${JSON.stringify(key)}`,
  )
}

function createParser(tokens) {
  let cursor = 0
  const peek = () => tokens[cursor]
  const next = () => tokens[cursor++]
  const expect = (kind, value) => {
    const token = next()
    if (!token || token.kind !== kind || (value !== undefined && token.value !== value)) {
      throw new Error(
        `Expected ${kind}${value !== undefined ? `(${value})` : ""}, got ${token ? `${token.kind}(${token.value})` : "EOF"}`,
      )
    }
    return token
  }

  function parseValue() {
    const token = peek()
    if (!token) throw new Error("Unexpected end of TLA+ value")
    if (token.kind === "string") {
      next()
      return token.value
    }
    if (token.kind === "number") {
      next()
      if (peek()?.kind === "op" && peek().value === "..") {
        next()
        const hi = expect("number").value
        const items = []
        for (let i = token.value; i <= hi; i += 1) items.push(i)
        return items
      }
      return token.value
    }
    if (token.kind === "ident") {
      next()
      if (token.value === "TRUE") return true
      if (token.value === "FALSE") return false
      return token.value
    }
    if (token.kind === "punct" && token.value === "{") return parseSet()
    if (token.kind === "op" && token.value === "<<") return parseTuple()
    if (token.kind === "punct" && token.value === "[") return parseRecord()
    if (token.kind === "punct" && token.value === "(") return parseFunction()
    throw new Error(`Unexpected token ${token.kind}(${token.value}) in TLA+ value`)
  }

  function parseSet() {
    expect("punct", "{")
    const items = []
    if (peek()?.kind === "punct" && peek().value === "}") {
      next()
      return items
    }
    for (;;) {
      items.push(parseValue())
      if (peek()?.kind === "punct" && peek().value === ",") {
        next()
        continue
      }
      expect("punct", "}")
      return items
    }
  }

  function parseTuple() {
    expect("op", "<<")
    const items = []
    if (peek()?.kind === "op" && peek().value === ">>") {
      next()
      return items
    }
    for (;;) {
      items.push(parseValue())
      if (peek()?.kind === "punct" && peek().value === ",") {
        next()
        continue
      }
      expect("op", ">>")
      return items
    }
  }

  function parseRecord() {
    expect("punct", "[")
    const record = {}
    if (peek()?.kind === "punct" && peek().value === "]") {
      next()
      return record
    }
    for (;;) {
      const key = expect("ident").value
      expect("op", "|->")
      defineOwnField(record, key, parseValue())
      if (peek()?.kind === "punct" && peek().value === ",") {
        next()
        continue
      }
      expect("punct", "]")
      return record
    }
  }

  function parseFunction() {
    expect("punct", "(")
    const first = parseValue()
    if (peek()?.kind === "punct" && peek().value === ")") {
      next()
      return first
    }
    expect("op", ":>")
    const mapping = {}
    defineOwnField(mapping, functionKeyString(first), parseValue())
    while (peek()?.kind === "op" && peek().value === "@@") {
      next()
      const key = parseValue()
      expect("op", ":>")
      defineOwnField(mapping, functionKeyString(key), parseValue())
    }
    expect("punct", ")")
    return mapping
  }

  return {
    parseValue,
    done: () => cursor === tokens.length,
  }
}

export function parseTlaValue(text) {
  const tokens = tokenizeTla(text)
  const parser = createParser(tokens)
  const value = parser.parseValue()
  if (!parser.done()) {
    throw new Error(`Trailing tokens in TLA+ value: ${text}`)
  }
  return value
}

export function parseTlaTraceModule(text) {
  const states = []
  const lines = text.split(/\r?\n/)
  let current = null
  let varName = null
  let varLines = []

  const flushVar = () => {
    if (current === null || varName === null) return
    defineOwnField(current, varName, parseTlaValue(varLines.join("\n")))
    varName = null
    varLines = []
  }

  const flushState = () => {
    flushVar()
    if (current !== null) {
      states.push(current)
      current = null
    }
  }

  for (const line of lines) {
    if (/^-{4,}\s+MODULE\b/.test(line) || /^={4,}/.test(line)) {
      flushState()
      continue
    }
    const header = line.match(/^STATE_(\d+)\s*==\s*(.*)$/)
    if (header) {
      flushState()
      current = {}
      const rest = header[2].trim()
      if (rest.length > 0) {
        const inlineVar = rest.match(/^(?:\/\\\s*)?([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$/)
        if (inlineVar) {
          varName = inlineVar[1]
          varLines = [inlineVar[2]]
        }
      }
      continue
    }
    if (current === null) continue
    const assignment = line.match(/^\/\\\s*([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$/)
    if (assignment) {
      flushVar()
      varName = assignment[1]
      varLines = [assignment[2]]
      continue
    }
    if (varName === null) {
      const bareAssignment = line.match(/^\s*([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$/)
      if (bareAssignment) {
        varName = bareAssignment[1]
        varLines = [bareAssignment[2]]
        continue
      }
    }
    if (varName !== null && line.trim().length > 0) {
      varLines.push(line)
    }
  }
  flushState()
  return states
}

export async function resolveTlcRuntime({
  tlcJar = process.env.TLC_JAR,
  javaBin = process.env.JAVA_BIN,
  install = false,
  signal,
} = {}) {
  if (tlcJar) {
    if (!existsSync(tlcJar)) {
      throw new Error(`TLC jar not found at ${tlcJar}`)
    }
    return { tlcJar: resolve(tlcJar), javaBin: javaBin || "java" }
  }
  const checkout = process.env.NESSA_DOCS_ROOT
  if (checkout) {
    const cacheModule = await import(
      pathToFileURL(join(resolve(checkout), "dist/server/server/model-check/cache.js"))
        .href
    )
    const checker = cacheModule.createCheckerCache()
    const status = install ? await checker.install(signal) : await checker.status()
    if (status.state !== "ready") {
      throw new Error(
        `TLC checker is not ready (${status.state}): ${status.message ?? ""}`,
      )
    }
    const runtime = await checker.runtime()
    if (!runtime) {
      throw new Error("TLC checker reported ready but returned no runtime paths")
    }
    const tlcJar = runtime.jar ?? runtime.tlcJar
    const javaBin = runtime.java ?? runtime.javaBin
    if (
      typeof tlcJar !== "string" ||
      !tlcJar ||
      typeof javaBin !== "string" ||
      !javaBin
    ) {
      throw new Error(
        `TLC checker returned incomplete runtime paths: ${JSON.stringify(runtime)}`,
      )
    }
    return { tlcJar, javaBin }
  }
  throw new Error(
    "TLC runtime unavailable: set TLC_JAR or NESSA_DOCS_ROOT (see scripts/state-docs/README.md).",
  )
}

function runCommand(command, args, { cwd, signal }) {
  return new Promise((resolvePromise, rejectPromise) => {
    const child = spawn(command, args, {
      cwd,
      stdio: ["ignore", "pipe", "pipe"],
      signal,
    })
    let stdout = ""
    let stderr = ""
    child.stdout.setEncoding("utf8")
    child.stderr.setEncoding("utf8")
    child.stdout.on("data", (chunk) => {
      stdout += chunk
    })
    child.stderr.on("data", (chunk) => {
      stderr += chunk
    })
    child.on("error", rejectPromise)
    child.on("close", (code) => {
      resolvePromise({ code: code ?? 1, stdout, stderr })
    })
  })
}

const CONFIG_KEYWORD =
  /^\s*(?:SPECIFICATION|INIT|NEXT|CONSTANTS?|INVARIANTS?|PROPERT(?:Y|IES)|(?:ACTION_)?CONSTRAINTS?|SYMMETRY|VIEW|ALIAS|POSTCONDITION|CHECK_DEADLOCK)\b/
const PROPERTY_KEYWORD = /^\s*PROPERT(?:Y|IES)\b/

export function withoutProperties(config) {
  let inProperties = false
  return config
    .split("\n")
    .filter((line) => {
      if (CONFIG_KEYWORD.test(line)) inProperties = PROPERTY_KEYWORD.test(line)
      return !inProperties
    })
    .join("\n")
}

export async function simulateTraces({
  specPath,
  configPath,
  seed = 1,
  depth = 25,
  traces = 5,
  runtime,
  signal,
}) {
  if (!Number.isInteger(seed)) throw new Error(`Invalid seed: ${seed}`)
  if (!Number.isInteger(depth) || depth < 1) throw new Error(`Invalid depth: ${depth}`)
  if (!Number.isInteger(traces) || traces < 1)
    throw new Error(`Invalid traces count: ${traces}`)

  const resolvedSpec = resolve(specPath)
  const resolvedConfig = resolve(configPath)
  const resolvedRuntime = runtime ?? (await resolveTlcRuntime({ signal }))
  const workDir = await mkdtemp(join(tmpdir(), "nessa-tla-trace-"))
  const prefix = join(workDir, "trace")
  const metaDir = join(workDir, "meta")

  try {
    const specText = await readFile(resolvedSpec, "utf8")
    const moduleMatch = /^----+\s+MODULE\s+([A-Za-z0-9_]+)\s+----+/m.exec(specText)
    const moduleName = moduleMatch?.[1] ?? basename(resolvedSpec, ".tla")
    const tlcSpec = join(workDir, `${moduleName}.tla`)
    const tlcConfig = join(workDir, `${moduleName}.cfg`)
    const config = withoutProperties(await readFile(resolvedConfig, "utf8"))
    await writeFile(tlcSpec, specText, "utf8")
    await writeFile(tlcConfig, config, "utf8")
    const args = [
      "-XX:+UseParallelGC",
      `-DTLA-Library=${dirname(resolvedSpec)}`,
      "-cp",
      resolvedRuntime.tlcJar,
      "tlc2.TLC",
      "-nowarning",
      "-cleanup",
      "-workers",
      "1",
      "-metadir",
      metaDir,
      "-simulate",
      `file=${prefix},num=${traces}`,
      "-depth",
      String(depth),
      "-seed",
      String(seed),
      "-config",
      tlcConfig,
      tlcSpec,
    ]
    const result = await runCommand(resolvedRuntime.javaBin, args, {
      cwd: workDir,
      signal,
    })
    if (result.code !== 0) {
      throw new Error(
        `TLC simulation failed (exit ${result.code}) for ${resolvedSpec}: ${result.stdout}\n${result.stderr}`,
      )
    }
    const entries = await readdir(workDir)
    const traceFiles = entries
      .map((name) => {
        const match = name.match(/^trace_\d+_(\d+)$/)
        return match ? { name, index: Number.parseInt(match[1], 10) } : null
      })
      .filter((entry) => entry !== null)
      .sort((left, right) => left.index - right.index)

    const parsed = []
    for (const file of traceFiles) {
      const content = await readFile(join(workDir, file.name), "utf8")
      const states = parseTlaTraceModule(content)
      if (states.length > 0) {
        parsed.push({ index: file.index, states })
      }
    }
    if (parsed.length === 0) {
      throw new Error(`TLC simulation produced no traces for ${resolvedSpec}`)
    }
    return {
      spec: resolvedSpec,
      config: resolvedConfig,
      seed,
      depth,
      traces: parsed,
    }
  } finally {
    await rm(workDir, { recursive: true, force: true })
  }
}

function parseCliArgs(argv) {
  const parsed = {
    help: false,
    install: false,
    seed: 1,
    depth: 25,
    traces: 5,
    spec: null,
    config: null,
    out: null,
  }
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i]
    if (arg === "--help") {
      parsed.help = true
      continue
    }
    if (arg === "--install") {
      parsed.install = true
      continue
    }
    const nextValue = () => {
      if (i + 1 >= argv.length) throw new Error(`Missing value for ${arg}`)
      i += 1
      return argv[i]
    }
    if (arg === "--spec") parsed.spec = nextValue()
    else if (arg === "--config") parsed.config = nextValue()
    else if (arg === "--out") parsed.out = nextValue()
    else if (arg === "--seed") parsed.seed = parseStrictInt(nextValue(), "--seed")
    else if (arg === "--depth") parsed.depth = parseStrictInt(nextValue(), "--depth")
    else if (arg === "--traces") parsed.traces = parseStrictInt(nextValue(), "--traces")
    else throw new Error(`Unknown argument: ${arg}`)
  }
  return parsed
}

async function main() {
  const args = parseCliArgs(process.argv.slice(2))
  if (args.help) {
    process.stdout.write(`${JSON.stringify({ ok: true, usage: USAGE })}\n`)
    return
  }
  if (!args.spec || !args.config) {
    process.exitCode = 2
    process.stdout.write(
      `${JSON.stringify({ ok: false, error: "invalid-arguments", usage: USAGE })}\n`,
    )
    return
  }
  const runtime = await resolveTlcRuntime({ install: args.install })
  const output = await simulateTraces({
    specPath: args.spec,
    configPath: args.config,
    seed: args.seed,
    depth: args.depth,
    traces: args.traces,
    runtime,
  })
  const json = `${JSON.stringify(output, null, 2)}\n`
  if (args.out) {
    await writeFile(resolve(args.out), json, "utf8")
  } else {
    process.stdout.write(json)
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    await main()
  } catch (error) {
    process.exitCode = 2
    process.stdout.write(
      `${JSON.stringify({ ok: false, error: "tla-trace-failed", message: error instanceof Error ? error.message : String(error) })}\n`,
    )
  }
}
