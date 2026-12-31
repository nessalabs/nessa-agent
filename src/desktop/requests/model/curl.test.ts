import { execFile } from "node:child_process"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { promisify } from "node:util"
import { expect, it } from "vitest"
import { curlOf } from "./curl"
import type { RequestText } from "./request"
import { localPageBounds } from "@nessa/client/internal"
import { toSend } from "./to-send"

const run = promisify(execFile)

const got = async (text: (port: number) => RequestText) => {
  const heard: {
    method?: string
    url?: string
    headers: readonly string[]
    body: string
  }[] = []
  const server = createServer((request, response) => {
    const parts: Buffer[] = []
    request.on("data", (part: Buffer) => parts.push(part))
    request.on("end", () => {
      const { method, url, rawHeaders } = request
      heard.push({
        ...(method ? { method } : {}),
        ...(url ? { url } : {}),
        headers: rawHeaders,
        body: Buffer.concat(parts).toString(),
      })
      response.end()
    })
  })
  await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready))
  const { port } = server.address() as AddressInfo
  const wanted = text(port)
  const command = curlOf(wanted)
  if (command === undefined) throw new Error("no command")
  await run("/bin/sh", ["-c", command.replace(/^curl/, "curl -q -s --noproxy '*'")])
  server.close()
  const checked = toSend(wanted, localPageBounds)
  if ("not" in checked) throw new Error(checked.not.why)
  return { heard, ready: checked.ready }
}

const nasty = `it's "$HOME" \`id\` $(id) \\ !! @file {a,b} [1-3]\n\tüñ%0a\n`

it.each([
  ["GET", "/a/../%2E/b?x=[1-3]&y={a,b}&z='$(id)'", ""],
  ["POST", "/o", nasty],
  ["POST", "/o", "@/etc/hostname"],
  ["DELETE", "/o/1", ""],
  ["PATCH", "/", "{}"],
  ["GET", "/search", "{}"],
  ["HEAD", "/", ""],
  ["OPTIONS", "/", ""],
])(
  "[APITEST-008|test|same-request] [APITEST-008|test|letters-of-the-shell] copies %s %s as it would be sent",
  async (method, path, body) => {
    const { heard, ready } = await got((port) => ({
      method,
      address: `http://127.0.0.1:${port}${path}`,
      headers: `X-Quote: ${"it's $HOME `id`"}\nX-Empty:\nX-At: @/etc/hostname`,
      body,
    }))
    expect(heard).toHaveLength(1)
    const [one] = heard
    expect(one).toMatchObject({ method, url: ready.path, body })
    const headers = one?.headers ?? []
    const valueOf = (name: string) => headers[headers.indexOf(name) + 1]
    for (const { name, value } of ready.headers) expect(valueOf(name)).toBe(value)
    expect(headers).not.toContain("Content-Type")
  },
)

it("[APITEST-008|test|no-copy-with-control-letters] gives no command that could act when it is pasted", () => {
  const text = { method: "POST", address: "localhost/", headers: "", body: "" }
  expect(curlOf({ ...text, body: "a\u001b[201~; id\n" })).toBeUndefined()
  expect(curlOf({ ...text, headers: "X: \u001b[201~" })).toBeUndefined()
  expect(curlOf({ ...text, address: "localhost/\u0007" })).toBeUndefined()
  expect(curlOf({ ...text, bodyFile: "a.json" })).toBeUndefined()
  expect(curlOf({ ...text, method: "X; id" })).toBeUndefined()
  expect(curlOf({ ...text, address: "localhost/{{id}}" })).toBeUndefined()
  expect(curlOf({ ...text, headers: "X-Name: Zo\u00eb" })).toBeUndefined()
  expect(curlOf({ ...text, address: "localhost/%2e%2e/x" })).toContain("--path-as-is")
  expect(curlOf({ ...text, body: "=ls" })).toContain("--data-raw '=ls'")
  expect(curlOf({ ...text, address: "https://example.com/a" })).toBe(
    "curl \\\n  -X POST \\\n  https://example.com/a",
  )
})
