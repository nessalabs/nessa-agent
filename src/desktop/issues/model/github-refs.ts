import { githubUrl } from "./github-view"

export type TextRun =
  | { readonly kind: "text"; readonly text: string }
  | { readonly kind: "reference"; readonly text: string; readonly url: string }

const reference =
  /(^|[^\w/#&])(?:([A-Za-z0-9][\w.-]{0,38})\/([\w.-]{1,100}))?#(\d{1,9})\b/g

export function githubReferences(text: string, repository?: string): readonly TextRun[] {
  const runs: TextRun[] = []
  let at = 0
  for (const match of text.matchAll(reference)) {
    const [, lead = "", owner, name, number] = match
    const start = (match.index ?? 0) + lead.length
    const named =
      owner !== undefined && name !== undefined ? `${owner}/${name}` : repository
    if (named === undefined) continue
    const url = githubUrl(`${named}#${number}`, "issues")
    if (url === null) continue
    if (start > at) runs.push({ kind: "text", text: text.slice(at, start) })
    const end = (match.index ?? 0) + match[0].length
    runs.push({ kind: "reference", text: text.slice(start, end), url })
    at = end
  }
  if (at < text.length) runs.push({ kind: "text", text: text.slice(at) })
  return runs
}
