(() => {
  try {
    const element = document.querySelector("[data-nessa-point]")
    if (!element) return null
    const key = Object.keys(element).find(
      (each) => each.startsWith("__reactFiber$") || each.startsWith("__reactInternalInstance$"),
    )
    if (!key) return null
    const names = []
    let source = null
    const whole = (text) => text.replace(/[\uD800-\uDFFF]/gu, "\uFFFD")
    const nameOf = (type) => {
      if (!type || typeof type === "string") return null
      const made = typeof type === "function" ? type : (type.render ?? type.type)
      const name = type.displayName ?? made?.displayName ?? made?.name
      return typeof name === "string" && name.length > 2 ? whole(name.slice(0, 80)) : null
    }
    const placeOf = (fiber) => {
      const written = fiber._debugSource
      if (typeof written?.fileName === "string")
        return `${written.fileName}:${Number(written.lineNumber) || 1}`
      const stack = fiber._debugStack?.stack
      if (typeof stack !== "string") return null
      for (const line of stack.split("\n").slice(0, 12)) {
        if (/node_modules|react-stack|jsx-(dev-)?runtime|\/chunk-/.test(line)) continue
        const file = /(https?:\/\/[^\s()]+?|\/[^\s()]+?):\d+:\d+\)?$/.exec(line.trim())?.[1]
        if (file) return file.startsWith("http") ? new URL(file).pathname : file
      }
      return null
    }
    let at = element[key]
    for (let step = 0; at && step < 200 && names.length < 6; step += 1, at = at.return) {
      source ??= placeOf(at)
      const name = nameOf(at.type)
      if (name && names.at(-1) !== name) names.push(name)
    }
    return names.length || source ? { names, source: source ? whole(source.slice(0, 300)) : null } : null
  } catch {
    return null
  }
})()
