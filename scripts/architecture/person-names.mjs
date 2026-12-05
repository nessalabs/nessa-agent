const module = "src/desktop/"
const owner = "src/desktop/teams/model/owner.ts"

export function personNameViolations(path, text) {
  if (!path.startsWith(module) || path === owner) return []
  if (/\.test\.tsx?$/.test(path)) return []
  const found = []
  if (/\bname\s*:[^,\n]*\bprincipalId\b/.test(text))
    found.push(
      "shows a principal id as a person's name: a person's name comes from personName in teams/model/owner.ts",
    )
  if (/\b(?:person|member|sharee|owner)\w*\??\.displayName\s*\?\?/i.test(text))
    found.push(
      "falls back from a person's displayName itself: personName in teams/model/owner.ts is the one fallback",
    )
  return found
}
