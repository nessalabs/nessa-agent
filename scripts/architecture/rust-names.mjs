const PRODUCT = [
  /^crates\/[^/]+\/(src|examples|benches)\//,
  /^crates\/[^/]+\/build\.rs$/,
  /^src-tauri\/src\//,
]

function entries(text) {
  if (!text.startsWith("{")) return [text]
  const found = []
  let depth = 0
  let start = 1
  for (let i = 0; i < text.length; i++) {
    if (text[i] === "{") depth++
    else if (text[i] === "}") depth--
    if (depth === 0 || (depth === 1 && text[i] === ",")) {
      found.push(text.slice(start, i))
      start = i + 1
    }
    if (depth === 0) break
  }
  return found.map((entry) => entry.trim())
}

function reaches(rest, [name, ...inward]) {
  const below = /^\s*::\s*/.exec(rest)
  if (!below) return /^\s*(?:as\b|[,;}]|$)/.test(rest)
  return entries(rest.slice(below[0].length)).some((entry) => {
    if (/^(?:\*|self\b)/.test(entry)) return true
    const raw = /^(?:r#)?(\w+)/.exec(entry)
    if (!raw || raw[1] !== name) return false
    return inward.length === 0 || reaches(entry.slice(raw[0].length), inward)
  })
}

export const isRustProduct = (path) =>
  path.endsWith(".rs") && PRODUCT.some((pattern) => pattern.test(path))

export function namesRustPath(code, crate, path) {
  return [...code.matchAll(new RegExp(`(?:\\br#)?\\b${crate}\\b`, "g"))].some((match) =>
    reaches(code.slice(match.index + match[0].length), path),
  )
}

function readPaths(tokens, at, before) {
  if (tokens[at] === "{") {
    const paths = []
    at += 1
    while (at < tokens.length && tokens[at] !== "}") {
      if (tokens[at] === ",") {
        at += 1
        continue
      }
      const read = readPaths(tokens, at, before)
      paths.push(...read.paths)
      at = Math.max(read.at, at + 1)
    }
    return { paths, at: at + 1 }
  }
  const path = tokens[at] === "self" ? before : [...before, tokens[at]]
  at += 1
  if (tokens[at] === "::" && /^(?:[\w{*])/.test(tokens[at + 1] ?? ""))
    return readPaths(tokens, at + 1, path)
  if (tokens[at] === "as") at += 2
  return { paths: [path], at }
}

export function rustPaths(code, crates) {
  let any = false
  for (const crate of crates) {
    if (code.includes(crate)) {
      any = true
      break
    }
  }
  if (!any) return []
  const tokens = code.match(/\w+|::|\S/g) ?? []
  return tokens.flatMap((token, at) =>
    crates.has(token)
      ? readPaths(tokens, at, []).paths.map((path) => path.join("::"))
      : [],
  )
}
