import { spawn } from "node:child_process"
import { readFileSync } from "node:fs"
import { join, relative } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

const settings = {
  checkOnSave: false,
  cargo: { targetDir: true, features: "all" },
  cachePriming: { enable: true },
  files: { exclude: ["node_modules", "target"] },
}

export function connect(program, args, options) {
  const server = spawn(program, args, { ...options, stdio: ["pipe", "pipe", "ignore"] })
  const waiting = new Map()
  const listeners = []
  let received = Buffer.alloc(0)
  let last = 0
  const send = (message) => {
    const text = JSON.stringify({ jsonrpc: "2.0", ...message })
    server.stdin.write(`Content-Length: ${Buffer.byteLength(text)}\r\n\r\n${text}`)
  }
  let ended
  const stop = (error) => {
    ended ??= error
    for (const { reject } of waiting.values()) reject(error)
    waiting.clear()
  }
  const take = (message) => {
    if (message.method !== undefined && message.id !== undefined)
      send({
        id: message.id,
        result:
          message.method === "workspace/configuration"
            ? message.params.items.map(() => null)
            : null,
      })
    else if (message.method !== undefined)
      for (const listener of listeners) listener(message)
    else {
      const { resolve, reject } = waiting.get(message.id)
      waiting.delete(message.id)
      if (message.error) reject(new Error(message.error.message))
      else resolve(message.result)
    }
  }
  server.on("error", stop)
  server.on("exit", (code, signal) =>
    stop(new Error(`${program} ended with ${code ?? signal}`)),
  )
  server.stdin.on("error", stop)
  server.stdout.on("data", (part) => {
    received = Buffer.concat([received, part])
    for (;;) {
      const head = received.indexOf("\r\n\r\n")
      if (head < 0) return
      const size = Number(
        /Content-Length: (\d+)/.exec(received.toString("ascii", 0, head))[1],
      )
      const end = head + 4 + size
      if (received.length < end) return
      const message = JSON.parse(received.toString("utf8", head + 4, end))
      received = received.subarray(end)
      take(message)
    }
  })
  return {
    notify: (method, params) => send({ method, params }),
    request: (method, params) =>
      new Promise((resolve, reject) => {
        if (ended) return reject(ended)
        last += 1
        waiting.set(last, { resolve, reject })
        send({ id: last, method, params })
      }),
    listen: (listener) => listeners.push(listener),
    ended: () => ended,
    end: () => server.kill(),
  }
}

export function lineIndex(text) {
  const starts = [0]
  for (let at = text.indexOf("\n"); at >= 0; at = text.indexOf("\n", at + 1))
    starts.push(at + 1)
  return {
    offset: ({ line, character }) => starts[line] + character,
    position(offset) {
      let low = 0
      let high = starts.length - 1
      while (low < high) {
        const middle = Math.ceil((low + high) / 2)
        if (starts[middle] <= offset) low = middle
        else high = middle - 1
      }
      return { line: low, character: offset - starts[low] }
    },
  }
}

export async function rustEdits({
  root,
  declared,
  command: [program, ...args] = ["rust-analyzer"],
  report,
}) {
  const server = connect(program, args, { cwd: root })
  const texts = new Map()
  const textOf = (file) => {
    if (!texts.has(file)) {
      const text = readFileSync(join(root, file), "utf8")
      texts.set(file, { text, lines: lineIndex(text) })
    }
    return texts.get(file)
  }
  const edits = []
  const missed = []
  const covered = new Map()
  let health
  try {
    const quiet = new Promise((resolve) =>
      server.listen(({ method, params }) => {
        if (method !== "experimental/serverStatus") return
        health = params
        if (params.quiescent) resolve()
      }),
    )
    await server.request("initialize", {
      processId: process.pid,
      rootUri: pathToFileURL(root).href,
      capabilities: {
        experimental: { serverStatusNotification: true },
        workspace: { workspaceEdit: { documentChanges: true } },
      },
      initializationOptions: settings,
    })
    server.notify("initialized", {})
    await quiet
    if (health.health === "error")
      throw new Error(`${program} can't read the code: ${health.message}`)
    if (health.message) report?.(`${program}: ${health.message}`)
    for (const { file, names } of declared) {
      if (names.length === 0) continue
      const uri = pathToFileURL(join(root, file)).href
      const { text, lines } = textOf(file)
      server.notify("textDocument/didOpen", {
        textDocument: { uri, languageId: "rust", version: 1, text },
      })
      for (const [index, { start, from, to }] of names.entries()) {
        if (index % 100 === 0) report?.(`${file}: ${index} of ${names.length}`)
        if (covered.get(`${file}:${start}`) === to) continue
        const answer = await server
          .request("textDocument/rename", {
            textDocument: { uri },
            position: lines.position(start),
            newName: to,
          })
          .catch((error) => {
            if (server.ended()) throw error
            return { refused: error.message }
          })
        if (!answer?.documentChanges) {
          missed.push({ file, start, from, to, why: answer?.refused })
          continue
        }
        for (const change of answer.documentChanges) {
          if (!change.edits) {
            missed.push({ file, start, from, to, why: `asks to ${change.kind} a file` })
            continue
          }
          const place = relative(root, fileURLToPath(change.textDocument.uri))
          const target = textOf(place)
          for (const { range, newText } of change.edits) {
            const first = target.lines.offset(range.start)
            const end = target.lines.offset(range.end)
            covered.set(`${place}:${first}`, newText)
            edits.push({
              file: place,
              start: first,
              end,
              from: target.text.slice(first, end),
              to: newText,
            })
          }
        }
      }
    }
  } finally {
    server.end()
  }
  return { edits, missed }
}
