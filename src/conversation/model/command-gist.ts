export interface GistProgram {
  readonly name: string
  readonly count: number
}

export interface CommandGist {
  readonly tool?: string
  readonly script?: string
  readonly fields: readonly (readonly [string, string])[]
  readonly programs: readonly GistProgram[]
  readonly hosts: readonly string[]
  readonly lined: boolean
}

const shells: ReadonlySet<string> = new Set(["bash", "sh", "zsh", "dash", "fish", "ksh"])

const shellHomes: ReadonlySet<string> = new Set([
  "/bin/",
  "/usr/bin/",
  "/usr/local/bin/",
  "/opt/homebrew/bin/",
])

const scriptFlags: ReadonlySet<string> = new Set(["-c", "-lc"])

function scriptOf(value: unknown): string | undefined {
  if (typeof value === "string") return value
  if (!Array.isArray(value) || value.length !== 3) return undefined
  const [shell, flag, script] = value as unknown[]
  if (typeof shell !== "string" || typeof flag !== "string" || typeof script !== "string")
    return undefined
  const slash = shell.lastIndexOf("/")
  const name = shell.slice(slash + 1)
  const home = shell.slice(0, slash + 1)
  if (!shells.has(name) || (home !== "" && !shellHomes.has(home))) return undefined
  if (!scriptFlags.has(flag)) return undefined
  return script
}

const plainWord = /^[A-Za-z0-9_@%+=:,./-]+$/

export function commandWords(value: unknown): string | undefined {
  const script = scriptOf(value)
  if (script !== undefined) return script.trim() === "" ? undefined : script
  if (!Array.isArray(value) || value.length === 0) return undefined
  const words = value as unknown[]
  return words.every((word) => typeof word === "string")
    ? words
        .map((word) =>
          plainWord.test(word) ? word : `'${word.replaceAll("'", "'\\''")}'`,
        )
        .join(" ")
    : undefined
}

const forces = /^(-f|--force|--force-with-lease(=.*)?|--force-if-includes|\+.+)$/

export function forcesPush(command: string): boolean {
  return read(command).words.some((word) => forces.test(word.text))
}

function toolCall(
  command: string,
): { tool: string; input: Record<string, unknown> } | undefined {
  const space = command.indexOf(" ")
  if (space <= 0) return undefined
  const rest = command.slice(space + 1).trim()
  if (!rest.startsWith("{")) return undefined
  try {
    const input = JSON.parse(rest) as unknown
    if (input === null || typeof input !== "object" || Array.isArray(input))
      return undefined
    return { tool: command.slice(0, space), input: input as Record<string, unknown> }
  } catch {
    return undefined
  }
}

interface Word {
  readonly text: string
  readonly starts: boolean
}

interface Break {
  readonly start: number
  readonly end: number
  readonly operator: ";" | "&&" | "||" | "|" | "|&"
}

interface Reading {
  readonly words: readonly Word[]
  readonly breaks: readonly Break[]
  readonly lined: boolean
}

export function read(script: string): Reading {
  const words: Word[] = []
  const breaks: Break[] = []
  let lined = true
  let text = ""
  let inWord = false
  let starts = true
  let quote: "'" | '"' | undefined
  let afterRedirect = false
  const end = () => {
    if (inWord) {
      words.push({ text, starts })
      starts = false
    }
    text = ""
    inWord = false
  }
  for (let index = 0; index < script.length; index++) {
    const char = script[index] ?? ""
    const next = script[index + 1]
    const wasRedirect = afterRedirect
    afterRedirect = false
    if (
      quote !== "'" &&
      (char === "`" ||
        (char === "$" &&
          (next === "(" || next === "'" || next === '"' || next === "{" || next === "[")))
    )
      lined = false
    if (quote) {
      if (char === quote) quote = undefined
      else if (char === "\\" && quote === '"' && next !== undefined)
        text += script[++index]
      else text += char
      continue
    }
    if (char === "'" || char === '"') {
      quote = char
      inWord = true
      continue
    }
    if (char === "\\" && next !== undefined) {
      if (next !== "\n") text += next
      index++
      inWord = inWord || next !== "\n"
      continue
    }
    if (char === "#" && !inWord) lined = false
    if (char === "<" && (next === "<" || next === "(")) lined = false
    if (char === ">" && next === "(") lined = false
    if (char === "(" || char === ")") lined = false
    if (char === "[" && next === "[" && !inWord) lined = false
    const redirect =
      (char === "&" && (wasRedirect || next === ">")) ||
      (char === "|" && wasRedirect && script[index - 1] === ">")
    afterRedirect = char === "<" || char === ">"
    if (";&|\n()".includes(char) && !redirect) {
      end()
      if (char !== "\n" && starts) lined = false
      starts = true
      const pair = char + (next ?? "")
      if (pair === ";;") lined = false
      if (pair === "&&" || pair === "||" || pair === "|&" || pair === ";;") {
        if (pair !== ";;") breaks.push({ start: index, end: index + 2, operator: pair })
        index++
      } else if (char === ";" || char === "|")
        breaks.push({ start: index, end: index + 1, operator: char })
      continue
    }
    if (char === " " || char === "\t") {
      end()
      continue
    }
    text += char
    inWord = true
  }
  if (quote) lined = false
  end()
  return { words, breaks, lined }
}

const leadsProgram: ReadonlySet<string> = new Set([
  "if",
  "then",
  "else",
  "elif",
  "while",
  "until",
  "do",
  "!",
  "time",
  "{",
])
const endsCompound: ReadonlySet<string> = new Set(["fi", "done", "}", "esac"])
const opensList: ReadonlySet<string> = new Set(["for", "select", "case", "function"])

const assignment = /^[A-Za-z_][A-Za-z0-9_]*=/

const addresses = /\b(?:https?|wss?|ftp):\/\/[^\s'"<>`]+/gi

function hostsIn(word: string): string[] {
  const hosts: string[] = []
  for (const [address] of word.matchAll(addresses)) {
    try {
      const host = new URL(address).hostname
      if (host.length > 0) hosts.push(host)
    } catch (ignored) {
      void ignored
    }
  }
  return hosts
}

function trimEnd(text: string): string {
  while (/[ \t\n]$/.test(text)) {
    const slashes = /\\*$/.exec(text.slice(0, -1))?.[0].length ?? 0
    if (slashes % 2 === 1) break
    text = text.slice(0, -1)
  }
  return text
}

export function scriptLines(script: string): string {
  const reading = read(script)
  if (!reading.lined) return script
  let out = ""
  let from = 0
  for (const { start, end, operator } of reading.breaks) {
    const step = trimEnd(script.slice(from, start))
    out +=
      operator === "|" || operator === "|&"
        ? `${step} ${operator}\n  `
        : `${step}${operator === ";" ? "" : " "}${operator}\n`
    from = end
    while (/[ \t\n]/.test(script[from] ?? "")) from++
  }
  out += trimEnd(script.slice(from))
  return trimEnd(out.replace(/^[ \t\n]+/, ""))
}

export function commandGist(command: string): CommandGist {
  const call = toolCall(command)
  const script = call ? scriptOf(call.input.command) : command
  const fields = call
    ? Object.entries(call.input)
        .filter(([name]) => script === undefined || name !== "command")
        .map(([name, value]) => [name, JSON.stringify(value)] as const)
    : []
  const reading = script === undefined ? { words: [], lined: false } : read(script)
  const programs = new Map<string, number>()
  const hosts: string[] = []
  let awaiting = true
  for (const word of reading.words) {
    if (word.starts) awaiting = true
    if (awaiting && !assignment.test(word.text)) {
      if (leadsProgram.has(word.text)) continue
      awaiting = false
      if (endsCompound.has(word.text) || opensList.has(word.text)) continue
      programs.set(word.text, (programs.get(word.text) ?? 0) + 1)
    }
    for (const host of hostsIn(word.text)) if (!hosts.includes(host)) hosts.push(host)
  }
  return {
    ...(call ? { tool: call.tool } : {}),
    ...(script !== undefined
      ? { script: reading.lined ? scriptLines(script) : script }
      : {}),
    fields,
    programs: reading.lined
      ? [...programs].map(([name, count]) => ({ name, count }))
      : [],
    hosts,
    lined: reading.lined,
  }
}
