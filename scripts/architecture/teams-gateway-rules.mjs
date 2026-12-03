/**
 * Gate 13 for teams: the gateway owns every rule about groups, and the
 * desktop's teams module only reads its answers.
 *
 * A group refusal code (`group_*`) is the gateway's answer. Inside
 * `src/desktop/teams/`, only the files that read an answer may name one:
 * `model/team-page.ts` turns a refused delete into what blocks it,
 * `ui/refusal-text.ts` gives each code its line, and `preview.tsx` stands in
 * for the gateway. Anywhere else, naming a code means the client is
 * predicting a refusal, which is a copy of the gateway's rule.
 */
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
