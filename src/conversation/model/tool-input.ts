export function lineDelta<Diff extends { readonly from: string; readonly to: string }>(
  diff: Diff,
): { added: number; removed: number } {
  const lines = (text: string) => (text === "" ? [] : text.replace(/\n$/, "").split("\n"))
  const before = new Map<string, number>()
  for (const line of lines(diff.from)) before.set(line, (before.get(line) ?? 0) + 1)
  let added = 0
  for (const line of lines(diff.to)) {
    const left = before.get(line) ?? 0
    if (left > 0) before.set(line, left - 1)
    else added++
  }
  let removed = 0
  for (const left of before.values()) removed += left
  return { added, removed }
}

export function jsonObject(
  text: string | undefined,
): Record<string, unknown> | undefined {
  if (!text) return undefined
  try {
    const value: unknown = JSON.parse(text)
    return value && typeof value === "object" && !Array.isArray(value)
      ? (value as Record<string, unknown>)
      : undefined
  } catch {
    return undefined
  }
}

export function mcpInput(
  input: Record<string, unknown> | undefined,
): Record<string, unknown> | undefined {
  const inner = input?.arguments
  return typeof input?.server === "string" &&
    typeof input.tool === "string" &&
    inner &&
    typeof inner === "object" &&
    !Array.isArray(inner)
    ? (inner as Record<string, unknown>)
    : input
}

export function reasonIn(args: Record<string, unknown> | undefined): string | undefined {
  const reason = args?.reason
  return typeof reason === "string" && reason.trim() !== "" ? reason.trim() : undefined
}

export const nessaShellNames: ReadonlySet<string> = new Set([
  "mcp__nessa__shell",
  "mcp.nessa.shell",
  "nessa.shell",
  "nessa_shell",
  "nessa/shell",
])

export function askedReason(toolName: string, argumentsJson: string): string | undefined {
  const input = jsonObject(argumentsJson)
  const wrapped =
    !toolName.startsWith("mcp__") && input?.server === "nessa" && input.tool === "shell"
  return wrapped || nessaShellNames.has(toolName) ? reasonIn(mcpInput(input)) : undefined
}

export interface CalledTool {
  readonly title: string
  readonly input: string
  readonly mcp?: {
    readonly server: string
    readonly tool: string
    readonly argumentsJson?: string
  }
}

const wrapperKeys: ReadonlySet<string> = new Set(["server", "tool", "arguments"])

function givenTo({ input, mcp }: CalledTool): Record<string, unknown> | undefined {
  const apart = jsonObject(mcp?.argumentsJson)
  if (apart) return apart
  const whole = jsonObject(input)
  const isWrapper =
    whole !== undefined &&
    Object.keys(whole).every((key) => wrapperKeys.has(key)) &&
    (!mcp || (whole.server === mcp.server && whole.tool === mcp.tool))
  return isWrapper ? mcpInput(whole) : whole
}

export function shellReason(tool: CalledTool): string | undefined {
  const { title, mcp } = tool
  const isShell = mcp
    ? mcp.server === "nessa" && mcp.tool === "shell"
    : nessaShellNames.has(title)
  return isShell ? reasonIn(givenTo(tool)) : undefined
}

export function toolWords(tool: CalledTool): string {
  const reason = shellReason(tool)
  if (reason) return reason
  const { title, mcp } = tool
  const called = mcp?.tool ?? /^(?:mcp__.+?__|mcp\.[^.\s]+\.)([\w.-]+)$/.exec(title)?.[1]
  const words = called?.replaceAll(/[_.-]+/g, " ").trim()
  return words ? words.charAt(0).toUpperCase() + words.slice(1) : title
}

export function toolInputShown(tool: CalledTool): string {
  const given = givenTo(tool)
  if (!given) return tool.input
  const command = shellReason(tool) && given.command
  return typeof command === "string" ? command : JSON.stringify(given, null, 2)
}
