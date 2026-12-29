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
  return false
}

function choicesIn(compound) {
  const found = []
  for (const { index } of compound.matchAll(/:(?:is|where)\(/g)) {
    const before = compound.slice(0, index)
    if (before.split("(").length !== before.split(")").length) continue
    let depth = 0
    for (let at = index; at < compound.length; at += 1) {
      if (compound[at] === "(") depth += 1
      if (compound[at] === ")") depth -= 1
      if (depth === 0 && compound[at] === ")") {
        found.push(pieces(compound.slice(compound.indexOf("(", index) + 1, at), /,/))
        break
      }
    }
  }
  return found
}

function reachesFar(selector, underHas = false) {
  const compounds = pieces(selector, /[\s>+~]/)
  const last = compounds.pop()
  const after = underHas || compounds.some((each) => each.includes(":has("))
  if (last === undefined || namesItself(last)) return false
  const choices = choicesIn(last)
  if (choices.length === 0) return after
  return choices.every((each) => each.some((choice) => reachesFar(choice, after)))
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
      if (!reachesFar(selector)) continue
      const last = pieces(selector, /[\s>+~]/).pop()
      failures.push(
        `"${selector.replace(/\s+/g, " ")}" ends in "${last}" after :has(). The browser then restyles every element like that in the window whenever anything is added anywhere. End it in a class, or set a custom property on the element with :has() and read it below.`,
      )
    }
  }
  return failures
}
