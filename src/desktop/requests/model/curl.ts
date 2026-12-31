import { shellWord } from "../../model/shell-word"
import type { RequestText } from "./request"
import { addressOf, headersOf, HIDDEN, toFillIn } from "./to-send"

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
  if (HIDDEN.test(body.replace(/[\n\t]/g, " "))) return undefined
  if ((bodyFile !== undefined && body === "") || (verb === "HEAD" && body !== ""))
    return undefined
  if (toFillIn(address) !== undefined) return undefined
  if (sent.ready.some(({ value }) => /[^\t -~]/.test(value))) return undefined
  const { isSecure, authority, path } = to.ready
  const hasKind = sent.ready.some(({ name }) => name.toLowerCase() === "content-type")
  const words = [
    ...(/[[\]]/.test(`${authority}${path}`) ? [["-g"]] : []),
    ...(/\/(?:\.|%2e)/i.test(path) ? [["--path-as-is"]] : []),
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
