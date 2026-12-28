import { normalizedPath } from "./rust-boundaries.mjs"

const ADAPTERS = [
  "crates/nessa-away/src/infrastructure/environment.rs",
  "crates/nessa-conversation-stores/src/infrastructure/environment.rs",
  "crates/nessa-conversation-stores/src/infrastructure/sandbox_environment.rs",
  "crates/nessa-conversation-stores/src/infrastructure/team_environment.rs",
]

const HOLDERS = [
  "crates/nessa-away/src/infrastructure/",
  "crates/nessa-conversation/src/application/",
  "crates/nessa-conversation-stores/src/infrastructure/",
  "crates/nessa-server/src/composition/",
]

const PORT = String.raw`(?:Environment|EnvironmentDeclaration|EnvironmentFuture)`

const IMPLEMENTS = new RegExp(
  String.raw`\bimpl\s*(?:<[^{;]*?>\s*)?(?:[\w:]*::)?Environment\s+for\b`,
)

const NAMES = new RegExp(
  [
    String.raw`(?:\bconversation::|\b(?:self|super)::(?:super::)*|(?<!::)\b)application::(?:environment::)?(?:${PORT}\b|\*|\{[^}]*?(?:\b${PORT}\b|\*))`,
    String.raw`\bEnvironmentDeclaration\b`,
    String.raw`\bEnvironmentFuture\b`,
    String.raw`\bin_process_environment\b`,
    String.raw`\bdyn\s+(?:[\w:]*::)?Environment\b`,
    IMPLEMENTS.source,
  ].join("|"),
)

function code(source) {
  return source.replace(/\/\/.*$/gm, "")
}

export function environmentPortViolations(path, source) {
  const file = normalizedPath(path)
  if (!file.startsWith("crates/") || !file.includes("/src/")) return []
  const text = code(source)
  const violations = []
  if (IMPLEMENTS.test(text) && !ADAPTERS.includes(file))
    violations.push(
      `the Environment port's adapters in product source are ${ADAPTERS.join(" and ")}; implement another only with the slice that adds its transport`,
    )
  else if (NAMES.test(text) && !HOLDERS.some((holder) => file.startsWith(holder)))
    violations.push(
      "only the conversation service, its environment adapters and composition may name the Environment port; a surface goes through the conversation service",
    )
  return violations
}
