import { safeHttpsUrl } from "./github-issues-model"

export type MarkdownSegment =
  | { readonly kind: "markdown"; readonly text: string }
  | {
      readonly kind: "details"
      readonly summary: string
      readonly body: string
      readonly open: boolean
    }

function extractAttr(attrs: string, name: string): string | undefined {
  const re = new RegExp(`\\b${name}\\s*=\\s*(?:"([^"]*)"|'([^']*)'|([^\\s>]+))`, "i")
  const match = re.exec(attrs)
  return match?.[1] ?? match?.[2] ?? match?.[3]
}

function stripTags(html: string): string {
  return html.replace(/<[^>]+>/g, "").trim()
}

function normalizeHtmlOutsideFences(input: string): string {
  const lines = input.replace(/\r\n/g, "\n").split("\n")
  const out: string[] = []
  let inFence = false
  let buffer: string[] = []

  const flush = () => {
    if (buffer.length === 0) return
    out.push(normalizeHtmlChunk(buffer.join("\n")))
    buffer = []
  }

  for (const line of lines) {
    if (/^\s*```/.test(line)) {
      if (!inFence) {
        flush()
        inFence = true
        out.push(line)
      } else {
        inFence = false
        out.push(line)
      }
      continue
    }
    if (inFence) {
      out.push(line)
    } else {
      buffer.push(line)
    }
  }
  flush()
  return out.join("\n")
}

function normalizeHtmlChunk(raw: string): string {
  let text = raw
  text = text.replace(/<!--[\s\S]*?-->/g, "")
  text = text.replace(/<relative-time\b[^>]*>([\s\S]*?)<\/relative-time>/gi, "$1")
  text = text.replace(
    /<picture\b[^>]*>([\s\S]*?)<\/picture>/gi,
    (_all, inner: string) => {
      const imgMatch = /<img\b([^>]*)>/i.exec(inner)
      if (!imgMatch) return ""
      const alt = extractAttr(imgMatch[1] ?? "", "alt")?.trim() ?? ""
      return alt
    },
  )
  text = text.replace(
    /<a\b([^>]*)>([\s\S]*?)<\/a>/gi,
    (_all, attrs: string, inner: string) => {
      const href = safeHttpsUrl(extractAttr(attrs, "href"))
      const label = stripTags(inner)
      if (!href) return label
      if (!label) return ""
      return `[${label}](${href})`
    },
  )
  text = text.replace(/<img\b([^>]*)>/gi, (_all, attrs: string) => {
    const alt = extractAttr(attrs, "alt")?.trim() ?? ""
    return alt
  })
  text = text.replace(
    /!\[[^\]]*\]\(https:\/\/(?:[a-z0-9-]+\.)*vercel\.com\/static\/status\/[^)\s]+\)\s*/gi,
    "",
  )
  text = text.replace(/<(?:strong|b)\b[^>]*>([\s\S]*?)<\/(?:strong|b)>/gi, "**$1**")
  text = text.replace(/<(?:em|i)\b[^>]*>([\s\S]*?)<\/(?:em|i)>/gi, "*$1*")
  text = text.replace(/<code\b[^>]*>([\s\S]*?)<\/code>/gi, "`$1`")
  text = text.replace(/<br\s*\/?>/gi, " ")
  text = text.replace(/<\/?(?:sup|sub|p|div|span|kbd)\b[^>]*>/gi, "")
  text = text.replace(/^\s*\[[^\]]+\]:\s*#[^\s]+\s*$/gm, "")
  text = text.replace(/\n{3,}/g, "\n\n")
  return text.trim()
}

export function splitGithubMarkdown(raw: string): readonly MarkdownSegment[] {
  const cleaned = raw.replace(/\r\n/g, "\n").replace(/<!--[\s\S]*?-->/g, "")
  const segments: MarkdownSegment[] = []
  const detailsRe = /<details(\b[^>]*)>([\s\S]*?)<\/details>/gi
  let last = 0
  let match: RegExpExecArray | null

  while ((match = detailsRe.exec(cleaned)) !== null) {
    if (match.index > last) {
      const before = normalizeHtmlOutsideFences(cleaned.slice(last, match.index))
      if (before) segments.push({ kind: "markdown", text: before })
    }
    const attrs = match[1] ?? ""
    const inner = match[2] ?? ""
    const summaryMatch = /<summary\b[^>]*>([\s\S]*?)<\/summary>/i.exec(inner)
    const summaryRaw = summaryMatch ? (summaryMatch[1] ?? "") : "Details"
    const bodyRaw = summaryMatch
      ? inner.slice(0, summaryMatch.index) +
        inner.slice(summaryMatch.index + summaryMatch[0].length)
      : inner
    const summary = normalizeHtmlChunk(summaryRaw) || "Details"
    const body = normalizeHtmlOutsideFences(bodyRaw)
    segments.push({
      kind: "details",
      summary,
      body,
      open: /\bopen\b/i.test(attrs),
    })
    last = detailsRe.lastIndex
  }

  if (last < cleaned.length) {
    const rest = normalizeHtmlOutsideFences(cleaned.slice(last))
    if (rest) segments.push({ kind: "markdown", text: rest })
  }

  return segments
}
