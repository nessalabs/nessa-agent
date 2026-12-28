import { maskRustNonCode } from "./rust-boundaries.mjs"

const SLICE =
  /\bfrom_str_radix\s*\(\s*&?\s*([A-Za-z_][A-Za-z0-9_]*)\s*\[([^[\]]{0,240})\]/g

export function radixIndexViolations(source) {
  if (!source.includes("from_str_radix")) return []
  const masked = maskRustNonCode(source)
  const fns = functions(masked)
  const failures = []
  for (const match of masked.matchAll(SLICE)) {
    if (!match[2].includes("..")) continue
    const name = match[1]
    const fn = tightest(fns, match.index)
    const before = fn ? masked.slice(fn.bodyStart, match.index) : ""
    if (proved(before, name)) continue
    const line = masked.slice(0, match.index).split("\n").length
    const range = match[2].replace(/\s+/g, " ").trim()
    failures.push(
      `${line}: \`from_str_radix(&${name}[${range}])\` indexes a \`&str\`. ` +
        `A character that spans that range panics — a 64-byte sha256 that was not ASCII did. ` +
        `Reject non-ASCII text before the index (\`if !${name}.is_ascii() { return … }\` or \`${name}.bytes().all(|byte| byte.is_ascii_hexdigit())\`), ` +
        `or take the range with \`${name}.get\`, which returns \`None\``,
    )
  }
  return failures
}

function proved(before, name) {
  const text = `\\b${name}\\s*\\.\\s*`
  const guards = [
    new RegExp(`!\\s*${text}is_ascii\\s*\\(\\s*\\)`, "g"),
    new RegExp(
      `\\b(?:if|assert!|debug_assert!)\\s*\\(?\\s*${text}is_ascii\\s*\\(\\s*\\)`,
      "g",
    ),
    new RegExp(
      `${text}bytes\\s*\\(\\s*\\)\\s*\\.\\s*all\\s*\\([^)]*\\b(?:is_ascii|matches!)`,
      "g",
    ),
    new RegExp(
      `${text}chars\\s*\\(\\s*\\)\\s*\\.\\s*all\\s*\\([^)]*\\b(?:is_ascii|matches!)`,
      "g",
    ),
  ]
  const rebound = new RegExp(`\\blet\\s+(?:mut\\s+)?${name}\\b|\\b${name}\\s*=[^=]`)
  return guards.some((guard) =>
    [...before.matchAll(guard)].some(
      (found) => !rebound.test(before.slice(found.index + found[0].length)),
    ),
  )
}

function functions(masked) {
  const found = []
  for (const match of masked.matchAll(/\bfn\b/g)) {
    let paren = 0
    let angle = 0
    let sawParen = false
    let bodyStart = -1
    for (let i = match.index + 2; i < masked.length; i += 1) {
      const character = masked[i]
      if (character === "(") {
        paren += 1
        sawParen = true
      } else if (character === ")") paren -= 1
      else if (character === "<" && paren === 0) angle += 1
      else if (character === ">" && paren === 0 && angle > 0) angle -= 1
      else if (character === "{" && paren === 0 && angle === 0 && sawParen) {
        bodyStart = i
        break
      } else if (
        (character === ";" ||
          (character === "," && !whereSeen(masked, match.index, i))) &&
        paren === 0 &&
        angle === 0
      )
        break
    }
    if (bodyStart < 0) continue
    let depth = 0
    let bodyEnd = bodyStart
    for (let j = bodyStart; j < masked.length; j += 1) {
      if (masked[j] === "{") depth += 1
      else if (masked[j] === "}") {
        depth -= 1
        if (depth === 0) {
          bodyEnd = j
          break
        }
      }
    }
    found.push({ bodyStart, bodyEnd })
  }
  return found
}

function whereSeen(masked, start, end) {
  return /\bwhere\b/.test(masked.slice(start, end))
}

function tightest(fns, index) {
  let best = null
  for (const fn of fns) {
    if (index < fn.bodyStart || index > fn.bodyEnd) continue
    if (!best || fn.bodyEnd - fn.bodyStart < best.bodyEnd - best.bodyStart) best = fn
  }
  return best
}
