const modules = ["src/desktop/", "src/conversation/", "src/panel/"]
const owner = "src/conversation/model/person-name.ts"
const where = "personName in conversation/model/person-name.ts"

export function personNameViolations(path, text) {
  if (!modules.some((module) => path.startsWith(module)) || path === owner) return []
  if (/\.test\.tsx?$/.test(path)) return []
  const found = []
  if (
    /\bname\s*[:=]\s*\{?[^,\n]*\b(?:principalId|author\.person|person)\b\s*\}?\s*(?:,|$)/m.test(
      text,
    )
  )
    found.push(
      `shows a principal id as a person's name: a person's name comes from ${where}`,
    )
  if (
    />\s*\{\s*(?:\w+\.)*(?:principalId|person)\s*\}\s*</.test(text) ||
    /\bname=\{\s*(?:\w+\.)*(?:principalId|person)\s*\}/.test(text)
  )
    found.push(
      `shows a principal id as a person's name: a person's name comes from ${where}`,
    )
  if (
    /\b(?:person|member|sharee|owner|author)\w*\??\.(?:displayName|personName)\s*\?\?/i.test(
      text,
    )
  )
    found.push(`falls back from a person's name itself: ${where} is the one fallback`)
  return found
}
