const heading = "Links:"

export function linkOf(text: string): string | null {
  const trimmed = text.trim()
  if (!trimmed || /\s/.test(trimmed)) return null
  const candidate = /^https?:\/\//i.test(trimmed) ? trimmed : `https://${trimmed}`
  if (!URL.canParse(candidate)) return null
  const url = new URL(candidate)
  if (url.protocol !== "https:" && url.protocol !== "http:") return null
  if (!url.hostname.includes(".")) return null
  return /^https?:\/\//i.test(trimmed) ? trimmed : url.href
}

export function withLink(notes: string, text: string): string | null {
  const link = linkOf(text)
  if (link === null) return null
  const lines = notes.split("\n")
  if (lines.some((line) => line.trim() === `- ${link}`)) return notes
  const at = lines.findIndex((line) => line.trim() === heading)
  if (at < 0)
    return [notes.trimEnd(), `${heading}\n- ${link}`].filter(Boolean).join("\n\n")
  let end = at + 1
  while (end < lines.length && lines[end].startsWith("- ")) end += 1
  return [...lines.slice(0, end), `- ${link}`, ...lines.slice(end)].join("\n")
}
