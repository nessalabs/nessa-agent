import { writeFileSync } from "node:fs"
import { connect, createServer, type Socket } from "node:net"

const [, , forwardsArg = "", readyFile = ""] = process.argv
const forwards = forwardsArg
  .split(",")
  .filter((entry) => entry.length > 0)
  .map((entry) => {
    const at = entry.indexOf("@")
    const colon = entry.indexOf(":")
    return {
      address: entry.slice(0, colon),
      port: Number(entry.slice(colon + 1, at)),
      socket: entry.slice(at + 1),
    }
  })

let listening = 0
const ready = () => {
  listening += 1
  if (listening === forwards.length && readyFile !== "")
    writeFileSync(readyFile, "ready\n")
}

const sockets = new Set<Socket>()

if (forwards.length === 0 && readyFile !== "") writeFileSync(readyFile, "ready\n")

for (const { address, port, socket } of forwards) {
  createServer((inside) => {
    const outside = connect(socket)
    sockets.add(inside)
    sockets.add(outside)
    const drop = () => {
      sockets.delete(inside)
      sockets.delete(outside)
    }
    inside.pipe(outside).pipe(inside)
    inside.on("error", () => outside.destroy())
    outside.on("error", () => inside.destroy())
    inside.on("close", drop)
    outside.on("close", drop)
  }).listen(port, address, ready)
}

const parent = process.ppid
setInterval(() => {
  if (process.ppid !== parent) {
    for (const sock of sockets) sock.destroy()
    process.exit(0)
  }
}, 500)
