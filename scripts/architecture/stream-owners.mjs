export const streamOwners = [
  {
    stream: "a conversation's read and live view",
    owners: {
      "src/desktop/": "src/desktop/workspace/adapters/gateway/gateway-source.ts",
      "src/": "src/conversation/adapters/gateway/effects.ts",
    },
    fakes: ["src/desktop/workspace/adapters/gateway/fake-gateway.ts"],
    patterns: [
      /\bsubscriptions\s*\.\s*(?:view|list|events)\s*\(/,
      /\bconversation\s*\.\s*(?:read|readEarlier)\s*\(/,
      /\b(?:ThreadSubscription|NessaThreadSubscriptionError|openThreadSubscription)\b/,
      /\b(?:client|nessa|connected\(\))\s*\.\s*subscribe\s*\(/,
      /["'`]conversation\.(?:readEarlier|subscribe|subscribeList|subscribeEvents|observe)["'`]/,
      /\bmethod\s*:\s*["'`]conversation\.read["'`]/,
    ],
  },
  {
    stream: "a project's issue feed",
    owners: { "src/": "src/desktop/issues/adapters/gateway/issue-gateway.ts" },
    fakes: [],
    patterns: [/\bsubscriptions\s*\.\s*issues\s*\(/, /["'`]issue\.subscribe["'`]/],
  },
  {
    stream: "the gateway's agent catalogue",
    owners: { "src/": "src/panel/adapters/agent-choices.ts" },
    fakes: [],
    patterns: [/\bsubscriptions\s*\.\s*agents\s*\(/, /["'`]agents\.subscribe["'`]/],
  },
]

function ownerFor(owners, path) {
  const app = Object.keys(owners)
    .filter((root) => path.startsWith(root))
    .sort((a, b) => b.length - a.length)[0]
  return app === undefined ? undefined : owners[app]
}

export function streamOwnerViolations(path, text, table = streamOwners) {
  if (!path.startsWith("src/") || /\.test\.tsx?$|(?:^|\/)testing\.tsx?$/.test(path))
    return []
  const violations = []
  for (const { stream, owners, fakes, patterns } of table) {
    const owner = ownerFor(owners, path)
    if (owner === undefined || owner === path || fakes.includes(path)) continue
    if (!patterns.some((pattern) => pattern.test(text))) continue
    violations.push(
      `opens ${stream}, which ${owner} already owns for this window. Read it through what that owner publishes (or add what you need to it) instead of a second client: a second reader keeps its own snapshot, retries and access-ended handling, and they disagree. See CODING_STANDARDS.md#authority-review`,
    )
  }
  return violations
}
