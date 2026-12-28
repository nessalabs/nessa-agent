const EXTERNAL_SHA_PATTERN = /^[^@\s]+@[0-9a-f]{40}$/
const USES_LINE_PATTERN = /^\s*(?:-\s+)?uses:\s*([^\s#]+)/
const EXPR_BLOCK_PATTERN = /\$\{\{([\s\S]*?)\}\}/g
const SECRET_REF_PATTERN = /\bsecrets(?:\.|\[)/

function referencesSecret(line) {
  for (const match of line.matchAll(EXPR_BLOCK_PATTERN)) {
    if (SECRET_REF_PATTERN.test(match[1])) return true
  }
  return false
}

function stripInlineComment(line) {
  let inSingle = false
  let inDouble = false
  for (let index = 0; index < line.length; index++) {
    const ch = line[index]
    if (ch === "'" && !inDouble) inSingle = !inSingle
    else if (ch === '"' && !inSingle) inDouble = !inDouble
    else if (
      ch === "#" &&
      !inSingle &&
      !inDouble &&
      (index === 0 || /\s/.test(line[index - 1]))
    ) {
      return line.slice(0, index)
    }
  }
  return line
}

function indentation(line) {
  const match = /^(\s*)/.exec(line)
  return match ? match[1].length : 0
}

export function workflowSecurityViolations(relativePath, text) {
  const violations = []
  const lines = text.split(/\r?\n/)
  const isWorkflow = relativePath.startsWith(".github/workflows/")

  let inJobs = false
  let envScope = null
  let envIndent = -1

  for (let index = 0; index < lines.length; index++) {
    const raw = lines[index]
    const stripped = stripInlineComment(raw)
    const trimmed = stripped.trim()
    if (!trimmed) continue

    const indent = indentation(stripped)
    const lineNumber = index + 1

    if (envScope !== null && indent <= envIndent) {
      envScope = null
      envIndent = -1
    }

    if (isWorkflow) {
      if (indent === 0) {
        inJobs = trimmed === "jobs:"
        if (trimmed === "env:") {
          envScope = "workflow"
          envIndent = 0
        }
      } else if (inJobs && indent === 4 && trimmed === "env:") {
        envScope = "job"
        envIndent = 4
      }
    }

    if (envScope !== null && indent > envIndent && referencesSecret(stripped)) {
      violations.push(
        `${relativePath}:${lineNumber}: ${envScope}-level env must not reference secrets.*; scope secrets to individual steps`,
      )
    }

    const usesMatch = USES_LINE_PATTERN.exec(stripped)
    if (usesMatch) {
      const target = usesMatch[1].replace(/^['"]|['"]$/g, "")
      if (target.startsWith("./") || target.startsWith("docker://")) continue
      if (!EXTERNAL_SHA_PATTERN.test(target)) {
        violations.push(
          `${relativePath}:${lineNumber}: external action '${target}' must be pinned to a full 40-character commit SHA`,
        )
      }
    }
  }

  return violations
}
