export interface DefinitionFileChange {
  path: string
  text?: string
  keepStart?: number
  keepEnd?: number
}

const encoder = new TextEncoder()
const decoder = new TextDecoder()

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

export function withEndingsOf(body: string, typed: string): string {
  const lines = body.match(/\r?\n/g) ?? []
  return lines.length > 0 && lines.every((end) => end === "\r\n")
    ? typed.replace(/\n/g, "\r\n")
    : typed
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

export function firstFile(name: string, description: string, body: string): string {
  return `---\nname: ${name}\ndescription: ${JSON.stringify(description)}\n---\n\n${body}`
}

export interface Heading {
  readonly line: number
  readonly from: number
  readonly isDeep: boolean
  readonly text: string
}

export function headingsOf(text: string): readonly Heading[] {
  const found: Heading[] = []
  let from = 0
  let fence: string | undefined
  text.split("\n").forEach((line, at) => {
    const mark = /^ {0,3}(`{3,}|~{3,})/.exec(line)?.[1]
    if (mark && fence === undefined) fence = mark
    else if (mark && fence && mark.startsWith(fence)) fence = undefined
    const heading = fence === undefined ? /^(#{1,4}) +(.+)/.exec(line) : null
    if (heading)
      found.push({
        line: at,
        from,
        isDeep: heading[1].length > 2,
        text: heading[2].replace(/[`*]/g, "").trim(),
      })
    from += line.length + 1
  })
  return found
}
