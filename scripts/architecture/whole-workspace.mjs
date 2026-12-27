const wholeSlice = [
  /(?:\(\s*(\w+)\s*(?::[^()]*)?\)|\b(\w+))\s*=>\s*(?:\1|\2)\s*\.\s*workspace\b(?!\s*[.?[\w])/,
  /\(\s*\{\s*workspace\s*\}\s*(?::[^()]*)?\)\s*=>\s*workspace\b(?!\s*[.?[\w])/,
]

export function wholeWorkspaceViolations(path, text) {
  if (!path.startsWith("src/desktop/") || /\.test\.tsx?$/.test(path)) return []
  return wholeSlice.some((pattern) => pattern.test(text))
    ? ["desktop code selects what it shows, never the whole workspace (ADR 238)"]
    : []
}
