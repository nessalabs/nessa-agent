const EXTERNAL_SHA_PATTERN = /^[^@\s]+@[0-9a-f]{40}$/
const USES_LINE_PATTERN = /^\s*(?:-\s+)?uses:\s*([^\s#]+)/
const SECRET_REF_PATTERN = /(?<![.\w-])secrets\b/i

function referencesSecret(text) {
  let index = 0
  while (index < text.length) {
    const start = text.indexOf("${{", index)
    if (start === -1) break
    let cursor = start + 3
    let unquoted = ""
    let closed = false
    while (cursor < text.length) {
      if (text[cursor] === "'") {
        cursor++
        while (cursor < text.length) {
          if (text[cursor] === "'") {
            if (text[cursor + 1] === "'") cursor += 2
            else {
              cursor++
              break
            }
          } else {
            cursor++
          }
        }
        continue
      }
      if (text[cursor] === "}" && text[cursor + 1] === "}") {
        closed = true
        cursor += 2
        break
      }
      unquoted += text[cursor]
      cursor++
    }
    if (closed && SECRET_REF_PATTERN.test(unquoted)) return true
    index = cursor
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

const YAML_ALIAS_PATTERN = /(?:^|[\s,{[:])\*[A-Za-z0-9_-]+/

function flushEnvEntry(violations, relativePath, envEntry) {
  if (!envEntry) return
  const joined = envEntry.lines.join("\n")
  if (referencesSecret(joined)) {
    violations.push(
      `${relativePath}:${envEntry.lineNumber}: ${envEntry.scope}-level env must not reference secrets.*; scope secrets to individual steps`,
    )
  } else if (YAML_ALIAS_PATTERN.test(joined)) {
    violations.push(
      `${relativePath}:${envEntry.lineNumber}: ${envEntry.scope}-level env must not use YAML aliases; inline non-secret values and scope secrets to individual steps`,
    )
  }
}

export function workflowSecurityViolations(relativePath, text) {
  const violations = []
  const lines = text.split(/\r?\n/)
  const isWorkflow = relativePath.startsWith(".github/workflows/")

  let inJobs = false
  let jobKeyIndent = -1
  let jobPropIndent = -1
  let envScope = null
  let envIndent = -1
  let envKeyIndent = -1
  let envEntry = null

  const flush = () => {
    flushEnvEntry(violations, relativePath, envEntry)
    envEntry = null
  }

  for (let index = 0; index < lines.length; index++) {
    const raw = lines[index]
    const stripped = stripInlineComment(raw)
    const trimmed = stripped.trim()
    if (!trimmed) continue

    const indent = indentation(stripped)
    const lineNumber = index + 1

    if (envScope !== null && indent <= envIndent) {
      flush()
      envScope = null
      envIndent = -1
      envKeyIndent = -1
    }

    if (isWorkflow && envScope === null) {
      if (indent === 0) {
        inJobs = trimmed === "jobs:"
        jobKeyIndent = -1
        jobPropIndent = -1
        const envMatch = /^env:(?:\s+(.*))?$/.exec(trimmed)
        if (envMatch) {
          envScope = "workflow"
          envIndent = 0
          envKeyIndent = -1
          if (envMatch[1]) {
            envEntry = {
              scope: envScope,
              lineNumber,
              lines: [envMatch[1]],
              blockScalar: false,
            }
          }
        }
      } else if (inJobs) {
        if (jobKeyIndent === -1) jobKeyIndent = indent
        if (indent === jobKeyIndent) {
          jobPropIndent = -1
        } else if (indent > jobKeyIndent) {
          if (jobPropIndent === -1) jobPropIndent = indent
          if (indent === jobPropIndent) {
            const envMatch = /^env:(?:\s+(.*))?$/.exec(trimmed)
            if (envMatch) {
              envScope = "job"
              envIndent = jobPropIndent
              envKeyIndent = -1
              if (envMatch[1]) {
                envEntry = {
                  scope: envScope,
                  lineNumber,
                  lines: [envMatch[1]],
                  blockScalar: false,
                }
              }
            }
          }
        }
      }
    }

    if (envScope !== null && indent > envIndent) {
      if (envEntry && envKeyIndent === -1) {
        envEntry.lines.push(stripped)
      } else {
        if (envKeyIndent === -1) envKeyIndent = indent
        if (indent <= envKeyIndent) {
          flush()
          envEntry = {
            scope: envScope,
            lineNumber,
            lines: [stripped],
            blockScalar: /:\s*[|>][+-]?\d*\s*$/.test(stripped),
          }
        } else if (envEntry) {
          envEntry.lines.push(envEntry.blockScalar ? raw : stripped)
        }
      }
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

  flush()
  return violations
}
