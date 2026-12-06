// Runs inside a sandbox runner's own network namespace: forwards the leader's
// loopback port to a unix socket the stress process serves, and answers as the
// package registry and as a host outside the policy on 10.99.0.1:443.
import { appendFileSync, readFileSync, writeFileSync } from "node:fs"
import { createServer as createTls } from "node:https"
import { connect, createServer } from "node:net"
import { join } from "node:path"

const [, , port, socket, folder, ready] = process.argv
export const INSIDE_ADDRESS = "10.99.0.1"
const packument = readFileSync(join(folder, "packument.json"))
const tarball = readFileSync(join(folder, "probe.tgz"))
let listening = 0
const up = () => {
  listening += 1
  if (listening === 2) writeFileSync(ready, "ready\n")
}

createServer((inside) => {
  const outside = connect(socket)
  inside.pipe(outside).pipe(inside)
  inside.on("error", () => outside.destroy())
  outside.on("error", () => inside.destroy())
}).listen(Number(port), "127.0.0.1", up)

createTls(
  {
    key: readFileSync(join(folder, "key.pem")),
    cert: readFileSync(join(folder, "cert.pem")),
  },
  (request, response) => {
    const host = (request.headers.host ?? "").split(":")[0]
    appendFileSync(
      join(folder, "requests.log"),
      `${host} ${request.method} ${request.url}\n`,
    )
    if (host !== "registry.npmjs.org") {
      response.end("outside reached")
    } else if (request.url.endsWith(".tgz")) {
      response.setHeader("content-type", "application/octet-stream")
      response.end(tarball)
    } else {
      response.setHeader("content-type", "application/json")
      response.end(packument)
    }
  },
).listen(443, INSIDE_ADDRESS, up)

const parent = process.ppid
setInterval(() => {
  if (process.ppid !== parent) process.exit(0)
}, 500)
