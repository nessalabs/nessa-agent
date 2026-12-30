import { shellWord } from "../../model/shell-word"
import type { RequestText } from "./request"
import { addressOf, headersOf } from "./to-send"

const ENDS_A_PASTE = /[\p{Cc}\p{Cf}\p{Co}\p{Cs}\u2028\u2029]/u

export function curlOf({
  method,
  address,
  headers,
  body,
  bodyFile,
}: RequestText): string | undefined {
  const to = addressOf(address)
  const sent = headersOf(headers)
  const verb = method.toUpperCase()
  if ("not" in to || "not" in sent || !/^[A-Z]+$/.test(verb)) return undefined
  if (ENDS_A_PASTE.test(body.replace(/[\n\t]/g, " "))) return undefined
  if ((bodyFile !== undefined && body === "") || (verb === "HEAD" && body !== ""))
    return undefined
  const { isSecure, authority, path } = to.ready
  const hasKind = sent.ready.some(({ name }) => name.toLowerCase() === "content-type")
  const words = [
    ...(/[[\]]/.test(`${authority}${path}`) ? [["-g"]] : []),
    ...(path.includes("/.") ? [["--path-as-is"]] : []),
    ...(verb === "HEAD"
      ? [["--head"]]
      : verb === "GET" && body === ""
        ? []
        : [["-X", verb]]),
    [`${isSecure ? "https" : "http"}://${authority}${path}`],
    ...sent.ready.map(({ name, value }) => [
      "-H",
      value === "" ? `${name};` : `${name}: ${value}`,
    ]),
    ...(body === "" || hasKind ? [] : [["-H", "Content-Type:"]]),
    ...(body === "" ? [] : [["--data-raw", body]]),
  ]
  return ["curl", ...words.map((each) => each.map(shellWord).join(" "))].join(" \\\n  ")
}
