import { isLoopback } from "../../browser/browser-forwards"
import { mostShownBytes, sizeWords } from "./answer"
import type { Answer, Listed, LookRefusal, NotAnswered, TextRefusal } from "./request"
import { ownRequest } from "./page"
import type { Hindrance, Ready } from "./to-send"

const HOST = /^(https?:\/\/[^/?#]+)(.*)$/i

export function placeOf(address: string): string {
  const [, host, rest] = HOST.exec(address) ?? []
  if (host === undefined || !isLoopback(host)) return address
  return rest === undefined || rest === "" ? "/" : rest
}

export const labelOf = ({
  id,
  name,
  address,
}: Pick<Listed, "id" | "name" | "address">): string =>
  id === ownRequest ? "New request" : (name ?? placeOf(address))

const lookWords: Readonly<Record<LookRefusal, string>> = {
  busy: "Too many projects are being read. Try again in a moment.",
  unanswered: "Nessa didn’t get an answer.",
  unavailable: "The files of this chat can’t be read right now.",
  not_allowed: "You need permission to use terminals in this project.",
}

export const refusalWords = (why: TextRefusal): string => {
  if (why === "gone") return "It isn’t in the files any more."
  if (why === "too_large") return "It is too large to show here."
  return lookWords[why]
}

export function hindranceWords(not: Hindrance): string {
  switch (not.why) {
    case "no_address":
      return "Type an address on this computer."
    case "bad_address":
      return "This address can’t be read."
    case "long_address":
      return "The address is too long."
    case "user_in_address":
      return "Take the user and password out of the address."
    case "elsewhere":
      return "It is on another computer. Nessa sends only to this one."
    case "https":
      return "Nessa can’t send over HTTPS yet. Use http."
    case "bad_method":
      return `Nessa can’t send ${not.method || "a request without a method"}.`
    case "hidden_letter":
      return `The ${not.in === "address" ? "address has" : "headers have"} a letter that can’t be seen.`
    case "to_fill_in":
      return `Type a value for {{${not.name}}} first.`
    case "bad_header":
      return `This header can’t be read: ${not.line.slice(0, 60)}`
    case "many_headers":
      return "There are too many headers."
    case "large_body":
      return "The body is too large to send."
    case "large_whole":
      return "It is too large to send at once. Shorten the body, headers or address."
    case "body_in_a_file":
      return `The body is in ${not.file}. Paste it here to send it.`
  }
}

export const targetWords = ({ port, path }: Ready): string => `localhost:${port}${path}`

export function notAnsweredWords(
  { why, mayHaveArrived }: NotAnswered,
  port: number | undefined,
): { readonly title: string; readonly words: string } {
  const at = port === undefined ? "that port" : `port ${port}`
  const maybe = mayHaveArrived ? "The request may have arrived." : "Nothing was sent."
  switch (why) {
    case "nothing_there":
      return mayHaveArrived
        ? { title: "It broke off", words: maybe }
        : {
            title: `Nothing answers on ${at}`,
            words: "Start the project’s server, then send it again.",
          }
    case "too_late":
      return { title: "It took too long", words: maybe }
    case "nessas_own_port":
      return { title: `Nessa itself uses ${at}`, words: "Use the port of your project." }
    case "not_allowed":
      return {
        title: "You can’t send this",
        words: "You need permission to use terminals in this project.",
      }
    case "busy":
      return { title: "Too many requests at once", words: "Try again in a moment." }
    case "unanswered":
      return { title: "Nessa didn’t get an answer", words: maybe }
  }
}

export function cutWords({ body, size, isCut }: Answer): string | undefined {
  const whole = isCut ? `more than ${sizeWords(size)}` : sizeWords(size)
  if (body.length < size)
    return body.length >= mostShownBytes
      ? `The first ${sizeWords(body.length)} of ${whole}`
      : `It broke off after ${sizeWords(body.length)} of ${whole}`
  return isCut && size > 0 ? `The first ${sizeWords(size)}. There is more.` : undefined
}
