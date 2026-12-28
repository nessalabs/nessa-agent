const tokens = ["/bin/", "sh", "bash", " ", "\t", "-lc", "-x", "a", "'"]
const strip = (command) => {
  let rest = command.replace(/^(?:\/bin\/)?(?:bash|zsh|sh)\s+(?:-[lc]+\s+)?/, "")
  if (rest.startsWith("'") && rest.endsWith("'")) rest = rest.slice(1, -1)
  return rest
}
const wrapped = (command) => /^(?:\/bin\/)?(?:bash|zsh|sh)\s+/.test(command)
const seen = new Set()
const rows = []
const walk = (prefix, depth) => {
  if (!seen.has(prefix)) {
    seen.add(prefix)
    rows.push([prefix, wrapped(prefix) ? strip(prefix) : null])
  }
  if (depth === 0) return
  for (const token of tokens) walk(prefix + token, depth - 1)
}
walk("", 4)
process.stdout.write(JSON.stringify(rows))
