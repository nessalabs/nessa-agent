import type { PermissionAsk } from "./permission-ask"
import { jsonObject, nessaShellNames } from "./tool-input"

export type AskedInput = Readonly<Record<string, unknown>>

export interface AskedTool {
  readonly server?: string
  readonly tool: string
  readonly input: AskedInput
  readonly readable: boolean
}

const builtInServers: ReadonlySet<string> = new Set([
  "nessa",
  "nessa-agents",
  "nessa-background",
  "nessa-beside",
  "nessa-bookmarks",
  "nessa-skills",
  "nessa-databases",
  "nessa-github",
  "nessa-issues",
  "nessa-machines",
  "nessa-records",
  "nessa-secrets",
  "nessa-services",
  "nessa-workflows",
])

export const builtIn = (server: string | undefined): boolean =>
  server !== undefined && builtInServers.has(server)

const isObject = (value: unknown): value is AskedInput =>
  value !== null && typeof value === "object" && !Array.isArray(value)

function calledInside(
  name: string,
  input: AskedInput,
): Omit<AskedTool, "readable"> | undefined {
  const { server, tool, arguments: args } = input
  if (Object.keys(input).length !== 3) return undefined
  if (typeof server !== "string" || typeof tool !== "string" || !isObject(args))
    return undefined
  return name === "execute" || name === `mcp.${server}.${tool}`
    ? { server, tool, input: args }
    : undefined
}

export function askedTool(
  ask: Pick<PermissionAsk, "toolName" | "argumentsJson">,
): AskedTool {
  const name = ask.toolName
  const read = jsonObject(ask.argumentsJson)
  const input: AskedInput = read ?? {}
  const readable = read !== undefined
  const harness = /^mcp__(.+?)__(.+)$/.exec(name)
  if (harness?.[1] && harness[2])
    return { server: harness[1], tool: harness[2], input, readable }
  const inside = calledInside(name, input)
  if (inside) return { ...inside, readable }
  if (nessaShellNames.has(name))
    return { server: "nessa", tool: "shell", input, readable }
  const slashed = /^([A-Za-z0-9_-]+)\/([A-Za-z0-9_-]+)$/.exec(name)
  if (slashed?.[1] && slashed[2] && builtIn(slashed[1]))
    return { server: slashed[1], tool: slashed[2], input, readable }
  return { tool: name, input, readable }
}
