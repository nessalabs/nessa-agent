import { createHash } from "node:crypto"

const OUTPUT_LIMIT = 16_384
const PREVIEW_LIMIT = 1024
const PART_LIMIT = 3300
const hash = (text) => createHash("sha256").update(text).digest("hex")

function prefix(text, limit) {
  let end = Math.min(text.length, limit)
  const left = text.charCodeAt(end - 1)
  const right = text.charCodeAt(end)
  if (left >= 0xd800 && left <= 0xdbff && right >= 0xdc00 && right <= 0xdfff) end--
  return text.slice(0, end)
}

function preview(value) {
  const text = String(value)
  return text.length <= PREVIEW_LIMIT
    ? text
    : `${prefix(text, PREVIEW_LIMIT)}\n[preview truncated; ${text.length} UTF-16 units; sha256=${hash(text)}]`
}

function parts(text) {
  const result = []
  for (let end = text.length; end > 0;) {
    const start = prefix(text, Math.max(0, end - PART_LIMIT)).length
    result.unshift(text.slice(start, end))
    end = start
  }
  return result
}

function annotation(message) {
  const data = message
    .replaceAll("%", "%25")
    .replaceAll("\r", "%0D")
    .replaceAll("\n", "%0A")
  return `::error title=Cargo test process failed::${data}\n`
}

export function withFailureAnnotations(run, write) {
  return async (command, args, io) => {
    let tail = ""
    let truncated = false
    function capture(chunk, forward) {
      truncated ||= tail.length + chunk.length > OUTPUT_LIMIT
      tail = (tail + chunk.slice(-OUTPUT_LIMIT)).slice(-OUTPUT_LIMIT)
      forward?.(chunk)
    }
    function report(outcome) {
      try {
        const text =
          `${preview(`${command} ${JSON.stringify(args)}`)} ${outcome()}\n` +
          `${truncated ? "Output truncated; last" : "Captured output; at most"} ${OUTPUT_LIMIT} characters:\n${tail}`
        const digest = hash(text)
        const chunks = parts(text)
        for (let index = chunks.length - 1; index >= 0; index--)
          write(
            annotation(
              `Retained report ${digest} part ${index + 1}/${chunks.length}\n${chunks[index]}`,
            ),
          )
      } catch {}
    }
    let code
    try {
      code = await run(command, args, {
        ...io,
        onStdout: (chunk) => capture(chunk, io.onStdout),
        onStderr: (chunk) => capture(chunk, io.onStderr),
      })
    } catch (error) {
      report(() => `failed: ${preview(error?.message ?? error)}`)
      throw error
    }
    if (code !== 0) report(() => `exited with ${preview(code)}`)
    return code
  }
}
