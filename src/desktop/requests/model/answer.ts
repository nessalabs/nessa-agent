import type { Answer } from "./request"

export type AnswerKind = "good" | "moved" | "wrong" | "failed"

export type Content =
  | { readonly is: "nothing" }
  | { readonly is: "events" }
  | { readonly is: "bytes"; readonly type?: string }
  | { readonly is: "text"; readonly text: string; readonly language: "json" | "text" }

export const mostShownBytes = 1024 * 1024
const MOST_LAID_OUT = 2 * 1024 * 1024
const DEEPEST = 100

const statusWords: ReadonlyMap<number, string> = new Map([
  [200, "OK"],
  [201, "Created"],
  [202, "Accepted"],
  [204, "No Content"],
  [206, "Partial Content"],
  [301, "Moved Permanently"],
  [302, "Found"],
  [303, "See Other"],
  [304, "Not Modified"],
  [307, "Temporary Redirect"],
  [308, "Permanent Redirect"],
  [400, "Bad Request"],
  [401, "Unauthorized"],
  [403, "Forbidden"],
  [404, "Not Found"],
  [405, "Method Not Allowed"],
  [406, "Not Acceptable"],
  [409, "Conflict"],
  [410, "Gone"],
  [413, "Content Too Large"],
  [415, "Unsupported Media Type"],
  [422, "Unprocessable Content"],
  [429, "Too Many Requests"],
  [500, "Internal Server Error"],
  [501, "Not Implemented"],
  [502, "Bad Gateway"],
  [503, "Service Unavailable"],
  [504, "Gateway Timeout"],
])

export const statusWord = (status: number): string =>
  [status, statusWords.get(status)].filter((word) => word !== undefined).join(" ")

export function kindOf(status: number): AnswerKind {
  if (status < 300) return "good"
  if (status < 400) return "moved"
  return status < 500 ? "wrong" : "failed"
}

export const headerOf = ({ headers }: Pick<Answer, "headers">, name: string) =>
  headers.find((each) => each.name.toLowerCase() === name)?.value

export function sizeWords(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  const isLarge = bytes >= 1024 * 1024
  const size = bytes / (isLarge ? 1024 * 1024 : 1024)
  return `${size.toFixed(size < 10 ? 1 : 0)} ${isLarge ? "MB" : "KB"}`
}

export const timeWords = (milliseconds: number): string =>
  milliseconds < 1000
    ? `${Math.round(milliseconds)} ms`
    : `${(milliseconds / 1000).toFixed(1)} s`

const isJson = (text: string): boolean => {
  try {
    JSON.parse(text)
    return true
  } catch {
    return false
  }
}

const PART = /"[^"\\]*(?:\\.[^"\\]*)*"|[[\]{},:]|[^\s"[\]{},:]+/g

export function laidOut(text: string): string | undefined {
  if (!isJson(text)) return undefined
  const parts = text.match(PART) ?? []
  const out: string[] = []
  let deep = 0
  let length = 0
  const put = (part: string) => {
    length += part.length
    out.push(part)
  }
  const line = () => put(`\n${"  ".repeat(deep)}`)
  for (const [at, part] of parts.entries()) {
    if (part === "{" || part === "[") {
      put(part)
      deep += 1
      const isEmpty = parts[at + 1] === (part === "{" ? "}" : "]")
      if (!isEmpty) line()
    } else if (part === "}" || part === "]") {
      deep -= 1
      const before = parts[at - 1]
      if (before !== "{" && before !== "[") line()
      put(part)
    } else {
      put(part === ":" ? ": " : part)
      if (part === ",") line()
    }
    if (deep > DEEPEST || length > MOST_LAID_OUT) return undefined
  }
  return out.join("")
}

function decoded(body: Uint8Array, type: string, isWhole: boolean): string | undefined {
  const charset = /charset\s*=\s*"?([^\s";]+)/i.exec(type)?.[1] ?? "utf-8"
  try {
    const text = new TextDecoder(charset, { fatal: true }).decode(body, {
      stream: !isWhole,
    })
    return text.includes("\0") ? undefined : text
  } catch {
    return undefined
  }
}

export function contentOf(answer: Answer): Content {
  const type = headerOf(answer, "content-type")
  if (type?.trim().toLowerCase().startsWith("text/event-stream")) return { is: "events" }
  if (answer.size === 0) return { is: "nothing" }
  const isWhole = !answer.isCut && answer.body.length === answer.size
  const text = decoded(answer.body, type ?? "", isWhole)
  if (text === undefined) return { is: "bytes", ...(type ? { type } : {}) }
  const json = isWhole ? laidOut(text) : undefined
  return json === undefined
    ? { is: "text", text, language: "text" }
    : { is: "text", text: json, language: "json" }
}
