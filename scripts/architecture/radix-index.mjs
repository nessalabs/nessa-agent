/**
 * Indexing a `&str` into `from_str_radix` panics on a character boundary.
 *
 * `text.len()` counts bytes. `&text[index * 2..index * 2 + 2]` then splits a
 * multibyte character and unwinds, which is how a stored sha256 of 64 bytes
 * that was not ASCII panicked in `unhex32` (`7f8b41e1`,
 * nessa-sandbox `sql_store.rs`, pull request 1771) instead of returning the
 * corruption error around it. `str::get` returns `None` for a range that is
 * not on a boundary. So does proving the text is ASCII first: `is_ascii`,
 * `bytes` (every ASCII byte is its own boundary), or `is_char_boundary`.
 * The proof has to appear before the index, in the same function. A comment
 * does not count; comments are blanked before the scan.
 */
import { maskRustNonCode } from "./rust-boundaries.mjs"

const SLICE =
  /\bfrom_str_radix\s*\(\s*&?\s*([A-Za-z_][A-Za-z0-9_]*)\s*\[([^[\]]{0,240})\]/g

export function radixIndexViolations(source) {
  const masked = maskRustNonCode(source)
  const fns = functions(masked)
  const failures = []
  for (const match of masked.matchAll(SLICE)) {
    if (!match[2].includes("..")) continue
    const name = match[1]
    const fn = tightest(fns, match.index)
    const before = fn
      ? masked.slice(fn.bodyStart, match.index)
      : masked.slice(0, match.index)
    if (proved(before, name)) continue
    const line = masked.slice(0, match.index).split("\n").length
    const range = match[2].replace(/\s+/g, " ").trim()
    failures.push(
      `${line}: \`from_str_radix(&${name}[${range}])\` indexes a \`&str\`. ` +
        `A character that spans that range panics — a 64-byte sha256 that was not ASCII did. ` +
        `Prove \`${name}\` is ASCII before the index (\`${name}.is_ascii()\`, \`${name}.bytes()\`, or \`${name}.is_char_boundary\`), ` +
        `or take the range with \`${name}.get\`, which returns \`None\``,
    )
  }
  return failures
}

function proved(before, name) {
  return new RegExp(`\\b${name}\\s*\\.\\s*(?:is_ascii|bytes|is_char_boundary)\\b`).test(
    before,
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
      } else if ((character === ";" || character === ",") && paren === 0 && angle === 0)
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

function tightest(fns, index) {
  let best = null
  for (const fn of fns) {
    if (index < fn.bodyStart || index > fn.bodyEnd) continue
    if (!best || fn.bodyEnd - fn.bodyStart < best.bodyEnd - best.bodyStart) best = fn
  }
  return best
}
