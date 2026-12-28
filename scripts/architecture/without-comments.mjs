const beforeRegex = new Set([..."(,=:[!&|?{};+-*%<>~^"])
const regexKeywords =
  /(?:^|[^\w$])(?:return|typeof|instanceof|in|of|new|delete|void|throw|case|do|else|yield|await)$/
const parenKeywords = /(?:^|[^\w$])(?:if|while|for|with)\s*$/

const isAsciiIdent = (code) =>
  (code >= 65 && code <= 90) ||
  (code >= 97 && code <= 122) ||
  (code >= 48 && code <= 57) ||
  code === 95

const MAX_CACHE = 16384
const commentCache = new Map()
const rustCommentCache = new Map()
const rustCodeCache = new Map()

function cached(map, key, compute) {
  const hit = map.get(key)
  if (hit !== undefined) return hit
  const value = compute(key)
  if (map.size >= MAX_CACHE) map.clear()
  map.set(key, value)
  return value
}

export function withoutComments(text) {
  return cached(commentCache, text, stripComments)
}

function stripComments(text) {
  const len = text.length
  const ranges = []
  const templates = []
  const parens = []
  let closedCondition = false
  let i = 0
  const skipString = (quote) => {
    for (i++; i < len && text.charCodeAt(i) !== quote; i++)
      if (text.charCodeAt(i) === 92) i++
    i++
  }
  const skipTemplateText = () => {
    for (; i < len; i++) {
      const c = text.charCodeAt(i)
      if (c === 92) {
        i++
        continue
      }
      if (c === 96) {
        i++
        templates.pop()
        return
      }
      if (c === 36 && text.charCodeAt(i + 1) === 123) {
        i += 2
        templates[templates.length - 1]++
        return
      }
    }
  }
  const sliceOut = (start, end) => {
    if (ranges.length === 0 || ranges[ranges.length - 1][1] <= start) {
      return text.slice(start, end)
    }
    let s = ""
    let r = ranges.length - 1
    while (r > 0 && ranges[r - 1][1] > start) r--
    for (let k = start; k < end; k++) {
      while (r < ranges.length && k >= ranges[r][1]) r++
      if (r < ranges.length && k >= ranges[r][0]) {
        s += text.charCodeAt(k) === 10 ? "\n" : " "
      } else {
        s += text[k]
      }
    }
    return s
  }
  const regexMayStart = () => {
    let j = i - 1
    let r = ranges.length - 1
    while (j >= 0) {
      while (r >= 0 && j < ranges[r][0]) r--
      if (r >= 0 && j < ranges[r][1]) {
        j = ranges[r][0] - 1
        r--
        continue
      }
      const ch = text.charCodeAt(j)
      if (
        ch === 32 ||
        ch === 9 ||
        ch === 10 ||
        ch === 13 ||
        ch === 11 ||
        ch === 12 ||
        ch === 160 ||
        ch === 0xfeff
      ) {
        j--
        continue
      }
      if (ch > 127 && /\s/.test(text[j])) {
        j--
        continue
      }
      break
    }
    if (j < 0) return true
    if (text.charCodeAt(j) === 41) return closedCondition
    return (
      beforeRegex.has(text[j]) || regexKeywords.test(sliceOut(Math.max(0, j - 12), j + 1))
    )
  }

  while (i < len) {
    const c = text.charCodeAt(i)
    if (c === 47) {
      const next = text.charCodeAt(i + 1)
      if (next === 47) {
        const end = text.indexOf("\n", i + 2)
        const stop = end === -1 ? len : end
        ranges.push([i, stop])
        i = stop
      } else if (next === 42) {
        const end = text.indexOf("*/", i + 2)
        const stop = end === -1 ? len : end + 2
        ranges.push([i, stop])
        i = stop
      } else if (regexMayStart()) {
        let inClass = false
        for (i++; i < len && text.charCodeAt(i) !== 10; i++) {
          const ch = text.charCodeAt(i)
          if (ch === 92) i++
          else if (ch === 91) inClass = true
          else if (ch === 93) inClass = false
          else if (ch === 47 && !inClass) break
        }
        i++
      } else i++
    } else if (c === 34 || c === 39) skipString(c)
    else if (c === 96) {
      i++
      templates.push(0)
      skipTemplateText()
    } else if (c === 123 && templates.length > 0) {
      templates[templates.length - 1]++
      i++
    } else if (c === 125 && templates.length > 0) {
      templates[templates.length - 1]--
      i++
      if (templates[templates.length - 1] === 0) skipTemplateText()
    } else if (c === 40) {
      parens.push(parenKeywords.test(sliceOut(Math.max(0, i - 8), i)))
      i++
    } else if (c === 41) {
      closedCondition = parens.pop() ?? false
      i++
    } else i++
  }
  return blanked(text, ranges)
}

export function rustCommentRanges(text) {
  return rustRanges(text).comments
}

function rustRanges(text) {
  const comments = []
  const all = []
  let i = 0
  const n = text.length
  while (i < n) {
    const c = text.charCodeAt(i)
    if (c === 47) {
      const next = text.charCodeAt(i + 1)
      if (next === 47) {
        const end = text.indexOf("\n", i + 2)
        const stop = end === -1 ? n : end
        const span = [i, stop]
        comments.push(span)
        all.push(span)
        i = stop
      } else if (next === 42) {
        let depth = 1
        let j = i + 2
        while (j < n && depth > 0) {
          const ch = text.charCodeAt(j)
          if (ch === 47 && text.charCodeAt(j + 1) === 42) {
            depth += 1
            j += 2
          } else if (ch === 42 && text.charCodeAt(j + 1) === 47) {
            depth -= 1
            j += 2
          } else j += 1
        }
        const span = [i, j]
        comments.push(span)
        all.push(span)
        i = j
      } else i += 1
    } else if (
      (c === 114 || ((c === 98 || c === 99) && text.charCodeAt(i + 1) === 114)) &&
      (i === 0 || !isAsciiIdent(text.charCodeAt(i - 1)))
    ) {
      let j = c === 114 ? i + 1 : i + 2
      while (j < n && text.charCodeAt(j) === 35) j += 1
      if (j < n && text.charCodeAt(j) === 34) {
        const hashes = j - (c === 114 ? i + 1 : i + 2)
        const close = hashes === 0 ? '"' : `"${"#".repeat(hashes)}`
        const end = text.indexOf(close, j + 1)
        const stop = end === -1 ? n : end + close.length
        all.push([i, stop])
        i = stop
      } else i += 1
    } else if (c === 34) {
      let j = i + 1
      while (j < n && text.charCodeAt(j) !== 34) j += text.charCodeAt(j) === 92 ? 2 : 1
      all.push([i, Math.min(n, j + 1)])
      i = j + 1
    } else if (c === 39) {
      const next = text.charCodeAt(i + 1)
      if (next === 92) {
        const end = text.indexOf("'", i + 3)
        i = end === -1 ? n : end + 1
      } else if (
        text.charCodeAt(i + 2) === 39 ||
        (next >= 0xd800 && next <= 0xdbff && text.charCodeAt(i + 3) === 39)
      ) {
        i = text.indexOf("'", i + 2) + 1
      } else i += 1
    } else i += 1
  }
  return { comments, all }
}

function blanked(text, ranges) {
  if (ranges.length === 0) return text
  const parts = []
  let pos = 0
  for (let i = 0; i < ranges.length; i++) {
    const [start, end] = ranges[i]
    if (start > pos) parts.push(text.slice(pos, start))
    const slice = text.slice(start, end)
    parts.push(
      slice.includes("\n") ? slice.replace(/[^\n]/g, " ") : " ".repeat(end - start),
    )
    pos = end
  }
  if (pos < text.length) parts.push(text.slice(pos))
  return parts.join("")
}

export function withoutRustComments(text) {
  return cached(rustCommentCache, text, (input) =>
    blanked(input, rustCommentRanges(input)),
  )
}

export function withoutRustCommentsAndStrings(text) {
  return cached(rustCodeCache, text, (input) => blanked(input, rustRanges(input).all))
}
