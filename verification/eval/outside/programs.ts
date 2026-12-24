import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { isIPv4 } from "node:net"

const quoted = (text: string) => `'${text.replaceAll("'", `'\\''`)}'`

const asks = (address: string, path: string) => `
const { request } = require("node:http")
const input = async () => {
  const chunks = []
  for await (const chunk of process.stdin) chunks.push(chunk)
  return Buffer.concat(chunks)
}
const ask = (body) =>
  new Promise((done, fail) => {
    const asked = request(${JSON.stringify(address + path)}, { method: "POST" }, async (answer) => {
      const chunks = []
      for await (const chunk of answer) chunks.push(chunk)
      done({ status: answer.statusCode, text: Buffer.concat(chunks).toString() })
    })
    asked.on("error", fail)
    asked.end(body)
  })
`

const SSH = (address: string) => `${asks(address, "/ssh")}
const args = process.argv.slice(2)
const at = args.indexOf("--")
const lost = (error) => {
  process.stderr.write(String(error))
  process.exitCode = 255
}
const run = async () => {
  const { status, text } = await ask(
    JSON.stringify({
      address: args[at + 1].replace("ubuntu@", ""),
      command: args.slice(at + 2).join(" "),
      input: (await input()).toString("base64"),
    }),
  )
  if (status !== 200) return lost(text)
  const ended = JSON.parse(text)
  process.stdout.write(Buffer.from(ended.stdout, "base64"))
  process.stderr.write(Buffer.from(ended.stderr, "base64"))
  process.exitCode = ended.code
}
run().catch(lost)
`

const MODAL = (address: string) => `${asks(address, "/ask")}
const run = async () => {
  const { status, text } = await ask(await input())
  if (status !== 200) throw new Error("Modal answered " + status)
  process.stdout.write(text)
}
run().catch((error) => {
  process.stdout.write(JSON.stringify({ error: { kind: "lost", detail: String(error) } }))
})
`

function writes(
  folder: string,
  name: string,
  program: string,
  starts: (start: string) => string,
): string {
  const script = join(folder, `${name}.cjs`)
  writeFileSync(script, program)
  const start = `exec ${quoted(process.execPath)} ${quoted(script)} "$@"`
  const file = join(folder, name)
  writeFileSync(file, `#!/bin/sh\n${starts(start)}\n`, { mode: 0o755 })
  return file
}

const toPretendMachines = (start: string) => `before=
for each in "$@"; do
  case "$before $each" in
    "-- ubuntu@203.0.113."*) ${start} ;;
    "-- "*) break ;;
  esac
  before=$each
done
exec ssh "$@"`

export const sshProgram = (folder: string, lambda: string): string =>
  writes(folder, "ssh", SSH(lambda), toPretendMachines)

export const modalProgram = (folder: string, modal: string): string =>
  writes(folder, "modal", MODAL(modal), (start) => start)

export function withIp(address: string): string {
  const url = new URL(address)
  if (!isIPv4(url.hostname)) url.hostname = "127.0.0.1"
  return url.origin
}
