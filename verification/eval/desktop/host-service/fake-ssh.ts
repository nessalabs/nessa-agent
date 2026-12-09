#!/usr/bin/env node
import { existsSync, readFileSync, rmSync } from "node:fs"
import { createConnection, createServer, type Server } from "node:net"
import { join } from "node:path"
import { systemProcesses } from "../../src/process.ts"

type HostEnvironmentFile = {
  readonly env: Readonly<Record<string, string>>
  readonly refuse?: string
}

type ControlReply = {
  readonly ok: boolean
  readonly said?: string
}

type ControlRequest = {
  readonly op: string
  readonly local?: string
  readonly remote?: string
}

const args = process.argv.slice(2)
const hosts = process.env.NESSA_FAKE_SSH_HOSTS
const end = args.indexOf("--")
const options = end < 0 ? args : args.slice(0, end)
const [alias, ...words] = end < 0 ? [] : args.slice(end + 1)
const processes = systemProcesses()

function fail(text: string): never {
  process.stderr.write(`${text}\n`)
  process.exit(255)
}

function flag(name: string): string | undefined {
  const at = options.indexOf(name)
  return at < 0 ? undefined : options[at + 1]
}

function readHost(): HostEnvironmentFile {
  const file = join(hosts ?? "/nonexistent", alias ?? "", "environment.json")
  if (!alias || !existsSync(file)) {
    fail(`ssh: Could not resolve hostname ${alias ?? ""}: Name or service not known`)
  }
  return JSON.parse(readFileSync(file, "utf8")) as HostEnvironmentFile
}

function ask(control: string, request: ControlRequest): Promise<ControlReply> {
  return new Promise((resolve) => {
    const socket = createConnection(control)
    let answer = ""
    socket.on("error", (error) =>
      resolve({
        ok: false,
        said: error.message,
      }),
    )
    socket.on("data", (chunk) => {
      answer += chunk.toString("utf8")
    })
    socket.on("end", () => {
      resolve(JSON.parse(answer || '{"ok":false,"said":"closed"}') as ControlReply)
    })
    socket.end(JSON.stringify(request))
  })
}

async function main(): Promise<void> {
  if (options.includes("-G")) {
    readHost()
    process.stdout.write(`hostname ${alias}.test\nuser nessa\nport 22\n`)
    process.exit(0)
  }

  const control = flag("-S")
  if (!control) fail("fake ssh: only -S control paths are supported")

  if (options.includes("-M")) {
    const environment = readHost()
    if (environment.refuse === "auth") {
      fail(`nessa@${alias}: Permission denied (publickey).`)
    }
    const forwards: Server[] = []
    rmSync(control, { force: true })
    const server = createServer({ allowHalfOpen: true }, (connection) => {
      connection.on("error", () => connection.destroy())
      let text = ""
      connection.on("data", (chunk) => {
        text += chunk.toString("utf8")
      })
      connection.on("end", () => {
        let request: ControlRequest
        try {
          request = JSON.parse(text) as ControlRequest
        } catch {
          connection.destroy()
          return
        }
        if (request.op === "check") {
          connection.end(JSON.stringify({ ok: true }))
          return
        }
        if (request.op === "exit") {
          connection.end(JSON.stringify({ ok: true }))
          for (const forward of forwards) forward.close()
          server.close()
          rmSync(control, { force: true })
          setTimeout(() => process.exit(0), 10)
          return
        }
        if (request.op === "forward" && request.local && request.remote) {
          rmSync(request.local, { force: true })
          const remoteTarget = request.remote
          const forward = createServer((client) => {
            if (environment.refuse === "forwarding") {
              process.stderr.write(
                "channel 2: open failed: administratively prohibited: open failed\n",
              )
              client.destroy()
              return
            }
            const upstream = createConnection(remoteTarget)
            upstream.on("error", () => client.destroy())
            client.on("error", () => upstream.destroy())
            client.pipe(upstream)
            upstream.pipe(client)
          })
          forward.listen(request.local, () =>
            connection.end(JSON.stringify({ ok: true })),
          )
          forwards.push(forward)
          return
        }
        connection.end(
          JSON.stringify({ ok: false, said: `unknown request ${request.op}` }),
        )
      })
    })
    server.listen(control)
    process.on("SIGTERM", () => {
      rmSync(control, { force: true })
      process.exit(0)
    })
    return
  }

  if (options.includes("-O")) {
    const op = flag("-O") ?? ""
    const forward = options.find((word) => word.startsWith("-L"))
    let request: ControlRequest = { op }
    if (op === "forward" && forward) {
      const spec = forward.slice(2)
      const at = spec.indexOf(":")
      request = { op, local: spec.slice(0, at), remote: spec.slice(at + 1) }
    }
    const answer = await ask(control, request)
    if (!answer.ok) fail(answer.said ?? "failed")
    if (op === "check") process.stderr.write(`Master running (pid=${process.pid})\n`)
    process.exit(0)
  }

  const environment = readHost()
  const alive = await ask(control, { op: "check" })
  if (!alive.ok) fail(alive.said ?? "master down")
  const env = { ...environment.env }
  const child =
    environment.refuse === "hang"
      ? null
      : processes.spawn({
          command: "sh",
          args: ["-c", words.join(" ")],
          cwd: env.HOME,
          env,
          tag: `fake-ssh-${process.pid}`,
          holdStdin: true,
          onStdout: (chunk) => {
            process.stdout.write(chunk)
          },
          onStderr: (chunk) => {
            process.stderr.write(chunk)
          },
        })
  if (child) {
    process.stdin.on("data", (chunk: Buffer) => {
      child.writeStdin?.(chunk)
    })
    process.stdin.on("end", () => {
      child.endStdin?.()
    })
    void child.exited.then((status) => {
      process.exit(status.signal ? 255 : (status.code ?? 255))
    })
  }
  const watch = setInterval(async () => {
    const master = await ask(control, { op: "check" })
    if (master.ok) return
    clearInterval(watch)
    if (child) processes.signalGroup(child.pid, "SIGKILL")
    fail("mux_client_read_packet: read header failed: Broken pipe")
  }, 250)
}

void main()
