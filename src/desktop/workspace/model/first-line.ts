import type { Nodes, RootContent } from "mdast"
import { fromMarkdown } from "mdast-util-from-markdown"
import { gfmFromMarkdown } from "mdast-util-gfm"
import { gfm } from "micromark-extension-gfm"
import { clipUtf8 } from "./artifacts"

const readBytes = 16 * 1024
const mostBytes = 255

const hidden =
  /[\p{Cc}\u00ad\u061c\u115f\u1160\u200b-\u200f\u2028-\u202e\u2060-\u206f\u2800\u3164\ufeff\uffa0]|\u034f|[\u17b4\u17b5]|[\u180b-\u180f]|[\ufe00-\ufe0f]|[\u{e0000}-\u{e0fff}]/gu
const joiner = /\u200c|\u200d|[\ufe00-\ufe0f]/u

const mostMarks = 2000
const openings = [1024, 4 * 1024, readBytes]
const tooDeep =
  /^(?![ \t]*(?:[-*_][ \t]*)+$)(?:[ \t]*(?:>|[-+*](?=[ \t])|\d{1,9}[.)](?=[ \t]))){64}/m

export function firstLineOf(markdown: string): string | undefined {
  const read = openingOf(markdown)
  if (read === undefined) return undefined
  try {
    for (const size of openings) {
      const part = wholeLines(read, size)
      const deep = part.search(tooDeep)
      if (deep >= 0) return firstLineIn(part.slice(0, deep))?.words
      if ((part.match(/[<[\]*_]/g)?.length ?? 0) > mostMarks) return undefined
      const found = firstLineIn(part)
      const mayLinkBelow = found?.hasBracket && read.includes("]:")
      if (part === read || (found?.isEnded && !mayLinkBelow)) return found?.words
    }
    return undefined
  } catch (cause) {
    if (cause instanceof RangeError) return undefined
    throw cause
  }
}

function wholeLines(text: string, size: number): string {
  if (text.length <= size) return text
  const blank = text.lastIndexOf("\n\n", size)
  return blank < 0
    ? text.slice(0, text.lastIndexOf("\n", size) + 1)
    : text.slice(0, blank + 2)
}

const endedByABlankLine: ReadonlySet<Nodes["type"]> = new Set([
  "heading",
  "paragraph",
  "table",
] as const)

function firstLineIn(markdown: string) {
  const { children } = fromMarkdown(markdown, undefined, {
    extensions: [gfm()],
    mdastExtensions: [gfmFromMarkdown()],
  })
  const blocks = children.flatMap((block) =>
    block.type === "list" ? block.children : [block],
  )
  for (const [at, block] of blocks.entries()) {
    for (const line of linesOf(block)) {
      const seen = seenWords(line)
      const words = seenWords(clipUtf8(seen, mostBytes))
      if (words === "") continue
      const isEnded =
        at + 1 < blocks.length ||
        (block.type === "heading" &&
          (block.position?.end.offset ?? markdown.length) < markdown.length) ||
        (endedByABlankLine.has(block.type) && markdown.endsWith("\n\n")) ||
        (words !== seen && !/[*_~`<]/.test(seen))
      return { words, isEnded, hasBracket: seen.includes("[") }
    }
  }
  return undefined
}

const inline: ReadonlySet<Nodes["type"]> = new Set([
  "emphasis",
  "strong",
  "delete",
  "link",
  "linkReference",
  "tableCell",
] as const)
const unseen: ReadonlySet<Nodes["type"]> = new Set([
  "image",
  "imageReference",
  "footnoteDefinition",
  "footnoteReference",
  "definition",
] as const)

function linesOf(block: RootContent): string[] {
  const lines = [""]
  const write = (words: string) => {
    lines[lines.length - 1] += words
  }
  const visit = (node: Nodes) => {
    if (unseen.has(node.type)) return
    if (node.type === "break") lines.push("")
    else if (node.type === "html") {
      if (/^<br[\s/>]/i.test(node.value)) lines.push("")
    } else if (node.type === "text") write(node.value.replace(/\r?\n|\r/g, " "))
    else if (node.type === "inlineCode") write(node.value)
    else if (node.type === "code") lines.push(...node.value.split(/\r\n|\r|\n/), "")
    else if ("children" in node) {
      if (!inline.has(node.type)) lines.push("")
      const children = isEmptyTask(node) ? node.children.slice(1) : node.children
      children.forEach(visit)
      if (node.type === "tableCell") write(" ")
      else if (!inline.has(node.type)) lines.push("")
    }
  }
  visit(block)
  return lines
}

function isEmptyTask(node: Nodes): boolean {
  if (node.type !== "listItem") return false
  const [first] = node.children
  if (first?.type !== "paragraph") return false
  const [words, ...more] = first.children
  return more.length === 0 && words?.type === "text" && /^\[[ xX]\]$/.test(words.value)
}

function seenWords(text: string): string {
  return text
    .split(/(?:[^\S\ufeff]|\p{Cc})+/u)
    .map((word) => word.replace(hidden, (one) => (joiner.test(one) ? one : "")))
    .filter((word) => word.replace(hidden, "") !== "")
    .join(" ")
}

function openingOf(markdown: string): string | undefined {
  let text = markdown.replace(/^\ufeff/, "")
  const start = clipUtf8(markdown.slice(0, readBytes), readBytes)
  const cut = start.length < markdown.length
  if (cut) {
    const end = start.lastIndexOf("\n")
    if (end < 0) return undefined
    text = start.slice(0, end).replace(/^\ufeff/, "")
  }
  return afterFrontMatter(text, cut)
}

function afterFrontMatter(text: string, cut: boolean): string | undefined {
  const lines = text.split(/(?<=\n)/)
  const opened = lines[0]?.trimEnd()
  const ends = opened === "---" ? ["---", "..."] : opened === "+++" ? ["+++"] : undefined
  if (!ends || (lines[1] !== undefined && lines[1].trim() === "")) return text
  const end = lines.findIndex((line, at) => at > 0 && ends.includes(line.trimEnd()))
  if (end > 0) return lines.slice(end + 1).join("")
  return cut ? undefined : text
}

export function titled<File extends { readonly title?: string }>(
  file: File,
  title: string | undefined,
): File {
  if (title === file.title) return file
  const { title: _, ...rest } = file
  return { ...rest, ...(title === undefined ? {} : { title }) } as File
}
