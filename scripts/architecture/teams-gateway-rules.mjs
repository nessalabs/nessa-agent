const module = "src/desktop/teams/"
const readers = new Set([
  "src/desktop/teams/model/team-page.ts",
  "src/desktop/teams/ui/refusal-text.ts",
  "src/desktop/teams/preview.tsx",
])

export function teamsGatewayRuleViolations(path, text) {
  if (!path.startsWith(module) || readers.has(path)) return []
  if (/\.test\.tsx?$/.test(path)) return []
  if (!/["'`]group_[a-z_]+["'`]/.test(text)) return []
  return [
    "names a group refusal code: the gateway decides group changes, so only the files that read its answer may name one",
  ]
}
