export interface DefinitionFileChange {
  path: string
  text?: string
  keepStart?: number
  keepEnd?: number
}

const encoder = new TextEncoder()
const decoder = new TextDecoder("utf-8", { ignoreBOM: true })

export const bytesOf = (text: string) => encoder.encode(text).length

export interface Halves {
  readonly header: string
  readonly body: string
}

export function halvesOf(file: string, bodyAt: number): Halves {
  const bytes = encoder.encode(file)
  return {
    header: decoder.decode(bytes.subarray(0, bodyAt)),
    body: decoder.decode(bytes.subarray(bodyAt)),
  }
}

export function asTyped(body: string): string {
  return body.replace(/\r\n?/g, "\n")
}

export const shownBody = (body: string) =>
  asTyped(body)
    .replace(/^(?:[ \t]*\n)+/, "")
    .trimEnd()

const linesOf = (text: string) => text.match(/[^\r\n]*(?:\r\n|\r|\n)|[^\r\n]+$/g) ?? []
const endOf = (line: string) => /[\r\n]*$/.exec(line)?.[0] ?? ""
const wordsOf = (line: string) => line.slice(0, line.length - endOf(line).length)

export function withEndingsOf(file: string, body: string, typed: string): string {
  const old = linesOf(body)
  const next = linesOf(typed)
  const usual = endOf(linesOf(file)[0] ?? "") || "\n"
  const isSame = (a: string | undefined, b: string | undefined) =>
    a !== undefined &&
    b !== undefined &&
    wordsOf(a) === wordsOf(b) &&
    (endOf(a) === "") === (endOf(b) === "")
  const most = Math.min(old.length, next.length)
  let start = 0
  while (start < most && isSame(old[start], next[start])) start += 1
  let end = 0
  while (end < most - start && isSame(old.at(-1 - end), next.at(-1 - end))) end += 1
  const lines = [
    ...old.slice(0, start),
    ...next
      .slice(start, next.length - end)
      .map((line) => wordsOf(line) + (endOf(line) ? usual : "")),
    ...old.slice(old.length - end),
  ]
  return lines
    .map((line, at) =>
      line.endsWith("\r") && lines[at + 1]?.startsWith("\n") ? `${line}\n` : line,
    )
    .join("")
}

const splitsAPair = (text: string, at: number) =>
  /[\uD800-\uDBFF]/.test(text.charAt(at - 1)) && /[\uDC00-\uDFFF]/.test(text.charAt(at))

export function changeOf(
  path: string,
  before: string,
  after: string,
): DefinitionFileChange {
  if (before === after) return { path }
  const most = Math.min(before.length, after.length)
  let start = 0
  while (start < most && before[start] === after[start]) start += 1
  if (splitsAPair(before, start) || splitsAPair(after, start)) start -= 1
  let end = 0
  while (
    end < most - start &&
    before[before.length - 1 - end] === after[after.length - 1 - end]
  )
    end += 1
  if (splitsAPair(before, before.length - end) || splitsAPair(after, after.length - end))
    end -= 1
  return {
    path,
    text: after.slice(start, after.length - end),
    ...(start > 0 ? { keepStart: bytesOf(before.slice(0, start)) } : {}),
    ...(end > 0 ? { keepEnd: bytesOf(before.slice(before.length - end)) } : {}),
  }
}

export interface Heading {
  readonly line: number
  readonly from: number
  readonly isDeep: boolean
  readonly text: string
}

const plain = (words: string) => words.replace(/[`*]/g, "").trim()

export function headingsOf(text: string): readonly Heading[] {
  const found: Heading[] = []
  let from = 0
  let fence: string | undefined
  let above:
    { readonly line: number; readonly from: number; readonly text: string } | undefined
  text.split("\n").forEach((whole, at) => {
    const start = from
    from += whole.length + 1
    const line = whole.replace(/\r$/, "")
    const [, mark, after = ""] = /^ {0,3}(`{3,}|~{3,})(.*)$/.exec(line) ?? []
    if (fence !== undefined) {
      if (mark?.startsWith(fence) && after.trim() === "") fence = undefined
      above = undefined
      return
    }
    if (mark && !(mark.startsWith("`") && after.includes("`"))) {
      fence = mark
      above = undefined
      return
    }
    const heading = /^ {0,3}(#{1,4})[ \t]+(.*?)(?:[ \t]+#+)?[ \t]*$/.exec(line)
    const under = above && /^ {0,3}(=+|-+)[ \t]*$/.exec(line)?.[1]
    if (heading)
      found.push({
        line: at,
        from: start,
        isDeep: heading[1].length > 2,
        text: plain(heading[2]),
      })
    else if (above && under)
      found.push({ ...above, isDeep: false, text: plain(above.text) })
    const isText =
      !heading &&
      !under &&
      /^ {0,3}[^\s>#|]/.test(line) &&
      !/^ {0,3}([-+*]|\d+[.)]) /.test(line)
    above = isText ? { line: at, from: start, text: line } : undefined
  })
  return found
}
