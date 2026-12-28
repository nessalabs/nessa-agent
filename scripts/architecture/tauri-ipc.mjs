import { withoutComments } from "./without-comments.mjs"

export const TAURI_INVOKE_ALLOWLIST = new Set([
  "src/host/ipc.ts",
  "src/host/startup-actions.js",
])

export const RAW_TAURI_INVOKE_PATTERN = /\binvoke(?:<[^>]+>)?\s*\(/

function balancedSlice(text, openIndex, openChar, closeChar) {
  let depth = 0
  let inString = null
  for (let i = openIndex; i < text.length; i += 1) {
    const ch = text[i]
    if (inString) {
      if (ch === "\\") {
        i += 1
        continue
      }
      if (ch === inString) inString = null
      continue
    }
    if (ch === '"' || ch === "'" || ch === "`") {
      inString = ch
      continue
    }
    if (ch === openChar) depth += 1
    else if (ch === closeChar) {
      depth -= 1
      if (depth === 0) return text.slice(openIndex + 1, i)
    }
  }
  return null
}

function parseHandlerList(source, roleArm) {
  const clean = withoutComments(source)
  const armPattern = new RegExp(
    `Role::${roleArm}\\s*=>\\s*Box::new\\(\\s*tauri::generate_handler!\\s*\\[`,
  )
  const match = armPattern.exec(clean)
  if (!match) return null
  const bracketIndex = match.index + match[0].length - 1
  const body = balancedSlice(clean, bracketIndex, "[", "]")
  if (body === null) return null

  const commands = []
  for (const rawLine of body.split("\n")) {
    const line = rawLine.trim()
    if (!line || line.startsWith("#[")) continue
    for (const part of line.split(",")) {
      const item = part.trim()
      if (!item || item.startsWith("#[")) continue
      const segments = item.split("::")
      const name = segments[segments.length - 1]?.trim()
      if (name && /^[a-zA-Z0-9_]+$/.test(name)) commands.push(name)
    }
  }
  return commands
}

export function parseRustHostCommands(libRsText) {
  const nessa = parseHandlerList(libRsText, "Nessa")
  const panel = parseHandlerList(libRsText, "Panel")
  if (!nessa || !panel) {
    return {
      commands: null,
      error:
        "could not parse Role::Nessa / Role::Panel generate_handler! lists in src-tauri/src/lib.rs",
    }
  }
  const nessaSet = new Set(nessa)
  const panelSet = new Set(panel)
  const commands = new Map()
  for (const name of new Set([...nessa, ...panel])) {
    const inNessa = nessaSet.has(name)
    const inPanel = panelSet.has(name)
    commands.set(name, inNessa && inPanel ? "both" : inNessa ? "nessa" : "panel")
  }
  return { commands, error: null }
}

export function parseTsHostCommands(contractText) {
  const clean = withoutComments(contractText)
  const match = /export\s+interface\s+HostCommands\s*\{/.exec(clean)
  if (!match) {
    return {
      commands: null,
      error: "could not find export interface HostCommands in src/host/ipc-contract.ts",
    }
  }
  const braceIndex = match.index + match[0].length - 1
  const body = balancedSlice(clean, braceIndex, "{", "}")
  if (body === null) {
    return {
      commands: null,
      error: "unterminated HostCommands interface in src/host/ipc-contract.ts",
    }
  }

  const commands = new Map()
  const missingRoles = []
  let i = 0
  while (i < body.length) {
    while (i < body.length && /[\s;,]/.test(body[i])) i += 1
    if (i >= body.length) break

    let name = null
    if (body[i] === '"' || body[i] === "'") {
      const quote = body[i]
      const endQuote = body.indexOf(quote, i + 1)
      if (endQuote === -1) break
      name = body.slice(i + 1, endQuote)
      i = endQuote + 1
    } else {
      const idMatch = /^[A-Za-z0-9_]+/.exec(body.slice(i))
      if (!idMatch) {
        i += 1
        continue
      }
      name = idMatch[0]
      i += name.length
    }

    while (i < body.length && /\s/.test(body[i])) i += 1
    if (body[i] !== ":") {
      i += 1
      continue
    }
    i += 1
    while (i < body.length && /\s/.test(body[i])) i += 1
    if (body[i] !== "{") {
      i += 1
      continue
    }

    const entryBody = balancedSlice(body, i, "{", "}")
    if (entryBody === null) break
    i += entryBody.length + 2

    const roleMatch = /\brole\s*:\s*["'](nessa|panel|both)["']/.exec(entryBody)
    if (!roleMatch) {
      missingRoles.push(name)
      continue
    }
    commands.set(name, roleMatch[1])
  }

  if (missingRoles.length > 0) {
    return {
      commands: null,
      error: `HostCommands entries missing role ("nessa" | "panel" | "both"): ${missingRoles.join(", ")}`,
    }
  }
  return { commands, error: null }
}

export function tauriIpcParityFailures(libRsText, contractText) {
  const failures = []
  const rust = parseRustHostCommands(libRsText)
  if (rust.error) return [rust.error]
  const ts = parseTsHostCommands(contractText)
  if (ts.error) return [ts.error]

  for (const [name, rustRole] of rust.commands) {
    if (!ts.commands.has(name)) {
      failures.push(
        `src-tauri/src/lib.rs registers "${name}" (role: ${rustRole}), but it is missing from HostCommands in src/host/ipc-contract.ts`,
      )
      continue
    }
    const tsRole = ts.commands.get(name)
    if (tsRole !== rustRole) {
      failures.push(
        `command "${name}" has role "${rustRole}" in src-tauri/src/lib.rs but role "${tsRole}" in src/host/ipc-contract.ts`,
      )
    }
  }

  for (const name of ts.commands.keys()) {
    if (name.startsWith("plugin:")) continue
    if (!rust.commands.has(name)) {
      failures.push(
        `src/host/ipc-contract.ts declares "${name}" in HostCommands, but it is not registered in src-tauri/src/lib.rs`,
      )
    }
  }

  return failures
}

export function rawTauriInvokeViolations(path, text) {
  if (!path.startsWith("src/") || /\.(?:test|spec)\.(?:ts|tsx|js|mjs)$/.test(path)) {
    return []
  }
  if (TAURI_INVOKE_ALLOWLIST.has(path)) return []
  if (!RAW_TAURI_INVOKE_PATTERN.test(withoutComments(text))) return []
  return [
    "calls raw Tauri invoke() directly; route host IPC through invokeHost() or invokeHostBinary() in src/host/ipc.ts",
  ]
}
