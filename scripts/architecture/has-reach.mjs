const comments = /\/\*[\s\S]*?\*\//g
const ruleHead = /([^{};]*:has\([^{};]*)\{([^{}]*\{)?/g

function pieces(text, at) {
  const found = []
  let depth = 0
  let piece = ""
  for (const letter of text) {
    if (letter === "(" || letter === "[") depth += 1
    if (letter === ")" || letter === "]") depth -= 1
    if (depth === 0 && at.test(letter)) {
      found.push(piece)
      piece = ""
    } else piece += letter
  }
  return [...found, piece].map((each) => each.trim()).filter(Boolean)
}

function outsideParentheses(compound) {
  let depth = 0
  let kept = ""
  for (const letter of compound) {
    if (letter === "(") depth += 1
    if (depth === 0) kept += letter
    if (letter === ")") depth -= 1
  }
  return kept
}

function namesItself(compound) {
  if (compound === "body") return true
  const own = outsideParentheses(compound)
  if (/\.[\w-]/.test(own)) return true
  if (/\[(?!data-slot\b)(?:data-|[\w-]+[~|^$*]?=)/.test(own)) return true
  const choices = compound.match(/^:is\((.*)\)$/s)?.[1]
  return choices !== undefined && pieces(choices, /,/).every(namesItself)
}

export function hasReachViolations(path, source) {
  if (!path.endsWith(".css")) return []
  const failures = []
  for (const [, head, nested] of source.replace(comments, "").matchAll(ruleHead)) {
    if (nested)
      failures.push(
        `"${head.trim()}" has rules inside it, and this check can't tell how far they reach. Write them out as rules of their own.`,
      )
    for (const selector of pieces(head, /,/)) {
      const compounds = pieces(selector, /[\s>+~]/)
      const last = compounds.pop()
      if (!compounds.some((each) => each.includes(":has("))) continue
      if (namesItself(last)) continue
      failures.push(
        `"${selector.replace(/\s+/g, " ")}" ends in "${last}" after :has(). The browser then restyles every element like that in the window whenever anything is added anywhere. End it in a class, or set a custom property on the element with :has() and read it below.`,
      )
    }
  }
  return failures
}
