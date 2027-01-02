const foreign = [
  /(?:^|\/)(?:conversation|desktop|panel|onboarding|session|host|composition)(?:\/|$)/,
  /(?:^|\/)store$/,
  /^react(?:-dom)?(?:\/|$)/,
  /redux|^@reduxjs\//,
  /^@nessa-ui\//,
  /^@tauri-apps\//,
]

const outside = /^(?:\.\.\/)+(?!(?:model|application|adapters|index)(?:\/|$))/

export function chatCoreViolations(path, imports) {
  if (!path.startsWith("src/chat-core/") || path.includes(".test.")) return []
  return imports
    .filter((item) => outside.test(item) || foreign.some((pattern) => pattern.test(item)))
    .map(
      (item) =>
        `the chat core is used by the window and the panel, so it imports neither, and no screen or store: ${item}`,
    )
}
