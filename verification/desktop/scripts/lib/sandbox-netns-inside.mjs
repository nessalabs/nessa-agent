import { createHash } from "node:crypto"
import {
  appendFileSync,
  existsSync,
  readFileSync,
  statSync,
  writeFileSync,
} from "node:fs"
import { createServer as createTls } from "node:https"
import { connect, createServer } from "node:net"
import { join, normalize } from "node:path"

const [, , forwards, folder, ready] = process.argv
const ports = forwards.split(",").map((each) => {
  const at = each.indexOf("@")
  return { port: Number(each.slice(0, at)), socket: each.slice(at + 1) }
})
export const INSIDE_ADDRESS = "10.99.0.1"
const packument = readFileSync(join(folder, "packument.json"))
const tarball = readFileSync(join(folder, "probe.tgz"))
const git = JSON.parse(readFileSync(join(folder, "git.json"), "utf8"))
const repository = join(folder, "repository.git")

function served(request, response) {
  const [user, ...secret] = Buffer.from(
    (request.headers.authorization ?? "").replace(/^Basic /, ""),
    "base64",
  )
    .toString("utf8")
    .split(":")
  const password = secret.join(":")
  const path = new URL(request.url, "https://git").pathname
  appendFileSync(
    join(folder, "git.log"),
    `${JSON.stringify({ path, user, sha256: password && createHash("sha256").update(password).digest("hex") })}\n`,
  )
  if (!password) {
    response.writeHead(401, { "www-authenticate": 'Basic realm="git"' })
    return response.end()
  }
  const file = normalize(join(repository, path.slice(git.path.length)))
  if (
    !path.startsWith(git.path) ||
    !file.startsWith(`${repository}/`) ||
    !existsSync(file) ||
    !statSync(file).isFile()
  ) {
    response.writeHead(404)
    return response.end()
  }
  response.setHeader("content-type", "text/plain")
  response.end(readFileSync(file))
}

let listening = 0
const up = () => {
  listening += 1
  if (listening === ports.length + 1) writeFileSync(ready, "ready\n")
}

for (const { port, socket } of ports)
  createServer((inside) => {
    const outside = connect(socket)
    inside.pipe(outside).pipe(inside)
    inside.on("error", () => outside.destroy())
    outside.on("error", () => inside.destroy())
  }).listen(port, "127.0.0.1", up)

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
    if (host === git.host) {
      served(request, response)
    } else if (host !== "registry.npmjs.org") {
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
