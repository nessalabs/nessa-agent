import { isLoopback } from "../../browser/browser-forwards"
import type { Header, RequestText } from "./request"

export interface Address {
  readonly isSecure: boolean
  readonly authority: string
  readonly path: string
}

export interface Ready {
  readonly method: SendMethod
  readonly port: number
  readonly path: string
  readonly headers: readonly Header[]
  readonly body: Uint8Array
  readonly bracesInBody?: string
}

export type Hindrance =
  | { readonly why: "no_address" | "bad_address" | "long_address" }
  | { readonly why: "user_in_address" | "elsewhere" | "https" }
  | { readonly why: "bad_method"; readonly method: string }
  | { readonly why: "hidden_letter"; readonly in: "address" | "headers" }
  | { readonly why: "to_fill_in"; readonly name: string }
  | { readonly why: "bad_header"; readonly line: string }
  | { readonly why: "many_headers" | "large_body" | "large_whole" }
  | { readonly why: "body_in_a_file"; readonly file: string }

export type Checked<Value> = { readonly ready: Value } | { readonly not: Hindrance }

export const sendable = [
  "GET",
  "HEAD",
  "POST",
  "PUT",
  "PATCH",
  "DELETE",
  "OPTIONS",
] as const
export type SendMethod = (typeof sendable)[number]

export interface SendLimits {
  readonly pathCharacters: number
  readonly headers: number
  readonly headerNameCharacters: number
  readonly headerValueCharacters: number
  readonly bodyBytes: number
  readonly messageBytes: number
}

export const HIDDEN = /[\p{Cc}\p{Cf}\p{Co}\p{Cs}\u2028\u2029]/u
const roomForTheRest = 2048
const BRACES = /\{\{([^{}]*)\}\}/
const TOKEN = /^[!#$%&'*+.^_`|~0-9A-Za-z-]+$/
const NOT_IN_A_PATH = /[^A-Za-z0-9\-._~!$&'()*+,;=:@/?%[\]|]/gu
const BEYOND_LATIN = /[^\t -~\u{a0}-\u{ff}]/u

const not = (hindrance: Hindrance) => ({ not: hindrance })

export function addressOf(written: string): Checked<Address> {
  const text = written.trim()
  if (text === "") return not({ why: "no_address" })
  if (HIDDEN.test(text)) return not({ why: "hidden_letter", in: "address" })
  const whole = /^[a-z][a-z0-9+.-]*:\/\//i.test(text) ? text : `http://${text}`
  const parts = /^(https?):\/\/([^/?#]+)([^#]*)/i.exec(whole)
  if (parts === null) return not({ why: "bad_address" })
  const [, scheme = "", authority = "", rest = ""] = parts
  if (authority.includes("@")) return not({ why: "user_in_address" })
  if (!/^(?:[\p{L}\p{N}._-]+|\[[0-9a-f:.]+\])(?::\d+)?$/iu.test(authority))
    return not({ why: "bad_address" })
  if (!URL.canParse(`${scheme}://${authority}`)) return not({ why: "bad_address" })
  const path = rest.startsWith("/") ? rest : `/${rest}`
  return {
    ready: {
      isSecure: scheme.toLowerCase() === "https",
      authority,
      path: path.replace(NOT_IN_A_PATH, encodeURIComponent),
    },
  }
}

export function headersOf(written: string): Checked<readonly Header[]> {
  const headers: Header[] = []
  for (const line of written.split(/\r?\n/)) {
    if (line.trim() === "") continue
    const at = line.indexOf(":")
    const name = line.slice(0, at).trim()
    const value = line.slice(at + 1).trim()
    if (HIDDEN.test(line.replaceAll("\t", " ")))
      return not({ why: "hidden_letter", in: "headers" })
    if (at < 0 || !TOKEN.test(name) || BEYOND_LATIN.test(value))
      return not({ why: "bad_header", line: line.trim() })
    headers.push({ name, value })
  }
  return { ready: headers }
}

export const toFillIn = (text: string) => BRACES.exec(text)?.[1]?.trim()

export function toSend(text: RequestText, most: SendLimits): Checked<Ready> {
  const fillIn = toFillIn(text.address) ?? toFillIn(text.headers)
  if (fillIn !== undefined) return not({ why: "to_fill_in", name: fillIn })
  const address = addressOf(text.address)
  if ("not" in address) return address
  const { isSecure, authority, path } = address.ready
  if (!isLoopback(`http://${authority}`)) return not({ why: "elsewhere" })
  if (isSecure) return not({ why: "https" })
  const port = Number(new URL(`http://${authority}`).port || 80)
  if (port === 0) return not({ why: "bad_address" })
  if (path.length > most.pathCharacters) return not({ why: "long_address" })
  const written = text.method.toUpperCase()
  const method = sendable.find((each) => each === written)
  if (method === undefined) return not({ why: "bad_method", method: written })
  const headers = headersOf(text.headers)
  if ("not" in headers) return headers
  if (headers.ready.length > most.headers) return not({ why: "many_headers" })
  const long = headers.ready.find(
    ({ name, value }) =>
      name.length > most.headerNameCharacters ||
      value.length > most.headerValueCharacters,
  )
  if (long) return not({ why: "bad_header", line: long.name })
  if (text.bodyFile !== undefined && text.body === "")
    return not({ why: "body_in_a_file", file: text.bodyFile })
  const body = new TextEncoder().encode(text.body)
  if (body.length > most.bodyBytes) return not({ why: "large_body" })
  const head = JSON.stringify([path, headers.ready])
  const bodyAsSent = Math.ceil(body.length / 3) * 4
  if (
    new TextEncoder().encode(head).length + bodyAsSent >
    most.messageBytes - roomForTheRest
  )
    return not({ why: "large_whole" })
  const bracesInBody = toFillIn(text.body)
  return {
    ready: {
      method,
      port,
      path,
      headers: headers.ready,
      body,
      ...(bracesInBody === undefined ? {} : { bracesInBody }),
    },
  }
}
