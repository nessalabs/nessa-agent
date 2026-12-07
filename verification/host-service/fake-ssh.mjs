#!/usr/bin/env node
import { spawn } from "node:child_process"
import { existsSync, readFileSync, rmSync } from "node:fs"
import { createConnection, createServer } from "node:net"
import { join } from "node:path"

const args = process.argv.slice(2)
const hosts = process.env.NESSA_FAKE_SSH_HOSTS
const end = args.indexOf("--")
const options = end < 0 ? args : args.slice(0, end)
const [alias, ...words] = end < 0 ? [] : args.slice(end + 1)

function fail(text) {
  process.stderr.write(`${text}\n`)
  process.exit(255)
}

function flag(name) {
  const at = options.indexOf(name)
  return at < 0 ? undefined : options[at + 1]
}

function host() {
  const file = join(hosts ?? "/nonexistent", alias ?? "", "environment.json")
  if (!alias || !existsSync(file))
    fail(`ssh: Could not resolve hostname ${alias}: Name or service not known`)
  return JSON.parse(readFileSync(file, "utf8"))
}

function ask(control, request) {
  return new Promise((resolve) => {
    const socket = createConnection(control)
    let answer = ""
    socket.on("error", (error) =>
      resolve({
        ok: false,
        said: error.message,
      }),
    )
    socket.on("data", (chunk) => (answer += chunk))
    socket.on("end", () => resolve(JSON.parse(answer || '{"ok":false,"said":"closed"}')))
    socket.end(JSON.stringify(request))
  })
}

if (options.includes("-G")) {
  host()
  process.stdout.write(`hostname ${alias}.test\nuser nessa\nport 22\n`)
  process.exit(0)
}

const control = flag("-S")
if (!control) fail("fake ssh: only -S control paths are supported")

if (options.includes("-M")) {
  const environment = host()
  if (environment.refuse === "auth")
    fail(`nessa@${alias}: Permission denied (publickey).`)
  const forwards = []
  rmSync(control, { force: true })
  const server = createServer({ allowHalfOpen: true }, (connection) => {
    connection.on("error", () => connection.destroy())
    let text = ""
    connection.on("data", (chunk) => (text += chunk))
    connection.on("end", () => {
      let request
      try {
        request = JSON.parse(text)
      } catch {
        return connection.destroy()
      }
      if (request.op === "check") return connection.end(JSON.stringify({ ok: true }))
      if (request.op === "exit") {
        connection.end(JSON.stringify({ ok: true }))
        for (const forward of forwards) forward.close()
        server.close()
        rmSync(control, { force: true })
        return setTimeout(() => process.exit(0), 10)
      }
      if (request.op === "forward") {
        rmSync(request.local, { force: true })
        const forward = createServer((client) => {
          if (environment.refuse === "forwarding") {
            process.stderr.write(
              "channel 2: open failed: administratively prohibited: open failed\n",
            )
            return client.destroy()
          }
          const upstream = createConnection(request.remote)
          upstream.on("error", () => client.destroy())
          client.on("error", () => upstream.destroy())
          client.pipe(upstream)
          upstream.pipe(client)
        })
        forward.listen(request.local, () => connection.end(JSON.stringify({ ok: true })))
        forwards.push(forward)
        return
      }
      connection.end(JSON.stringify({ ok: false, said: `unknown request ${request.op}` }))
    })
  })
  server.listen(control)
  process.on("SIGTERM", () => {
    rmSync(control, { force: true })
    process.exit(0)
  })
} else if (options.includes("-O")) {
  const op = flag("-O")
  const forward = options.find((word) => word.startsWith("-L"))
  const request = { op }
  if (op === "forward") {
    const spec = forward.slice(2)
    const at = spec.indexOf(":")
    request.local = spec.slice(0, at)
    request.remote = spec.slice(at + 1)
  }
  const answer = await ask(control, request)
  if (!answer.ok) fail(answer.said)
  if (op === "check") process.stderr.write(`Master running (pid=${process.pid})\n`)
  process.exit(0)
} else {
  const environment = host()
  const alive = await ask(control, { op: "check" })
  if (!alive.ok) fail(alive.said)
  const env = { ...environment.env }
  const child =
    environment.refuse === "hang"
      ? null
      : spawn("sh", ["-c", words.join(" ")], {
          cwd: env.HOME,
          env,
          stdio: ["pipe", "inherit", "inherit"],
        })
  if (child) {
    process.stdin.pipe(child.stdin)
    child.stdin.on("error", () => {})
    child.on("exit", (code, signal) => process.exit(signal ? 255 : (code ?? 255)))
  }
  const watch = setInterval(async () => {
    const master = await ask(control, { op: "check" })
    if (master.ok) return
    clearInterval(watch)
    child?.kill("SIGKILL")
    fail("mux_client_read_packet: read header failed: Broken pipe")
  }, 250)
}
