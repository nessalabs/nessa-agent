import { appendFileSync, existsSync, readFileSync, writeSync } from "node:fs"
import { join } from "node:path"
import process from "node:process"
import { text } from "node:stream/consumers"

import { WebSocketServer } from "ws"

const folder = process.env.NESSA_STAND_IN_PHONES
appendFileSync(join(folder, "xcode.log"), `${process.env.DEVELOPER_DIR}\n`)
const node = (ref, role, label, x, y, w, h) => ({
  ref,
  role,
  label,
  enabled: true,
  frame: { x, y, w, h },
})
const usual = {
  width: 1206,
  height: 2622,
  orientation: "portrait",
  front: "com.apple.Preferences",
  screen: { width: 400, height: 800 },
  nodes: [
    node("@e1", "heading", "Settings", 0, 80, 400, 40),
    node("@e2", "button", "General", 20, 200, 360, 40),
  ],
}
const world = () => {
  const file = join(folder, "screen.json")
  return { ...usual, ...(existsSync(file) ? JSON.parse(readFileSync(file)) : {}) }
}

const drawnInside = {
  portrait: "landscape_left",
  landscape_left: "portrait_upside_down",
  portrait_upside_down: "landscape_right",
  landscape_right: "portrait",
}

const packet = (kind, bytes) => {
  const length = Buffer.alloc(4)
  length.writeUInt32BE(bytes.length + 1)
  return Buffer.concat([length, Buffer.from([kind]), bytes])
}

const large = Buffer.alloc(3_000_000, 7)

const shotOf = (isInner) => {
  const inner = join(folder, "inner.jpg")
  const picture = isInner && existsSync(inner) ? inner : join(folder, "picture.jpg")
  if (existsSync(picture)) return readFileSync(picture)
  return Buffer.alloc(100_000, isInner ? "inner" : "outer")
}

const part = (shot) =>
  Buffer.concat([
    Buffer.from(
      `--frame\r\nContent-Type: image/jpeg\r\nContent-Length: ${shot.length}\r\n\r\n`,
    ),
    shot,
    Buffer.from("\r\n"),
  ])

function stream(answer, note, isInner) {
  if (existsSync(join(folder, "picture.jpg")) || isInner())
    return void answer.write(packet(4, shotOf(isInner())))
  const start = Buffer.concat([
    packet(4, Buffer.from("seed")),
    packet(1, Buffer.from("how")),
    packet(2, large),
  ])
  answer.write(start.subarray(0, 7))
  let number = 0
  const more = () => {
    if (isInner()) return
    number += 1
    const bytes = Buffer.alloc(4)
    bytes.writeUInt32BE(number)
    if (answer.write(packet(3, bytes))) timer = setTimeout(more, 20)
    else answer.once("drain", more)
  }
  let timer = setTimeout(() => {
    answer.write(start.subarray(7))
    more()
  }, 20)
  answer.on("close", () => {
    clearTimeout(timer)
    note({ watched: number })
  })
}

export function simMiddleware({ basePath, device, authToken }) {
  const note = (line) =>
    appendFileSync(join(folder, `${device}.log`), `${JSON.stringify(line)}\n`)
  note({ opened: process.pid })
  writeSync(1, "[capture] Frame callbacks registered\n")
  const helper = `${basePath}/helper/${device}`
  const knows = ({ headers }) => headers.authorization === `Bearer ${authToken}`
  const now = {}
  const lines = new Set()
  const watching = new Set()
  let real = 0
  let bending
  let looked = 0
  const isInner = () => Boolean(world().folds) && (now.hinge ?? 0) >= 90
  const config = () => {
    const { width, height, orientation, folds } = { ...world(), ...now }
    if (!folds) return { width, height, orientation }
    if (looked < (world().unsure ?? 0)) return { width: 1398, height: 2034 }
    const hinge = now.hinge ?? 0
    const inner = isInner()
    return {
      width: inner ? 2007 : 1398,
      height: inner ? 2853 : 2034,
      orientation: inner ? drawnInside[orientation] : orientation,
      hingeDegrees: hinge,
      duoViewOrientation: orientation,
    }
  }
  const unfolded = () => {
    const { nodes, front } = world()
    const { width, height, orientation } = config()
    const [short, long] = [width / 3, height / 3]
    const isWide = orientation.startsWith("landscape")
    const [across, down] = isWide ? [long, short] : [short, long]
    const drawn = nodes.map((each) => {
      const { x, y, w, h } = each.frame
      const frame = {
        x: (x / 400) * across,
        y: (y / 800) * down,
        w: (w / 400) * across,
        h: (h / 800) * down,
      }
      return { ...each, frame }
    })
    const isSystem = front === "com.apple.springboard"
    const screen = isSystem
      ? { width: 466, height: 678 }
      : { width: short, height: long }
    return { screen, nodes: drawn }
  }
  const told = (kind, message) =>
    Buffer.concat([Buffer.from([kind]), Buffer.from(JSON.stringify(message))])
  const look = (say) => {
    say(200, config())
    looked += 1
    if (world().looks) note({ looked: true })
  }
  const tellAll = () => {
    for (const line of lines) line.send(told(0x82, config()))
  }
  const middleware = async (asked, answer, next) => {
    const say = (status, body) => {
      answer.writeHead(status, { "content-type": "application/json" })
      answer.end(JSON.stringify(body))
    }
    if (!knows(asked)) return say(401, { error: "unauthorized" })
    const { screen, nodes, folds, front, dies, hangs, noPicture, blind } = world()
    if (asked.url === `${helper}/config`)
      return world().deaf === process.pid
        ? say(500, { error: "no answer" })
        : look(say)
    if (asked.url === `${helper}/ax/snapshot?all=1`) {
      if (hangs) return
      if (dies) process.exit(1)
      if (blind)
        return say(503, {
          error: "ax_unavailable",
          message: "Accessibility unavailable on this simulator.",
        })
      return say(200, folds ? unfolded() : { screen, nodes })
    }
    if (asked.url === `${helper}/foreground`) return say(200, { bundleId: front })
    if (asked.url === `${helper}/stream.avcc`) {
      if (noPicture) return say(503, { error: "no_picture" })
      answer.writeHead(200, {
        "content-type": "application/octet-stream",
        connection: "keep-alive",
      })
      return stream(answer, note, isInner)
    }
    if (asked.url === `${helper}/stream.mjpeg`) {
      if (noPicture) return say(503, { error: "no_picture" })
      answer.writeHead(200, {
        "content-type": "multipart/x-mixed-replace; boundary=frame",
        connection: "keep-alive",
      })
      const show = () => answer.write(part(shotOf(isInner())))
      watching.add(show)
      answer.on("close", () => watching.delete(show))
      show()
      return void show()
    }
    if (asked.url === `${basePath}/pasteboard?device=${device}`) {
      note({ pasteboard: JSON.parse(await text(asked)).text })
      return say(200, { ok: true })
    }
    next()
  }
  const inputs = new WebSocketServer({ noServer: true })
  middleware.handleUpgrade = (asked, socket, head) => {
    if (!knows(asked) || asked.url !== `${helper}/ws`)
      return socket.end("HTTP/1.1 401 Unauthorized\r\n\r\n")
    inputs.handleUpgrade(asked, socket, head, (line) => {
      lines.add(line)
      line.on("close", () => lines.delete(line))
      line.send(told(0x82, config()))
      line.on("message", (data) => {
        const { ack, ...message } = JSON.parse(data.subarray(1).toString())
        const { refuses, shadowed, dies } = world()
        writeSync(1, "[input] sent\n")
        if (dies) process.exit(1)
        if (data[0] === 0x0e) {
          const ok = Boolean(world().folds)
          if (ok) {
            const from = real
            now.hinge = message.hinge
            tellAll()
            note({ folded: message.hinge })
            clearTimeout(bending)
            const bend = (part) => {
              real = from + (message.hinge - from) * part
              now.hinge = real
              tellAll()
              for (const show of watching) show()
              if (part < 1) bending = setTimeout(() => bend(part + 0.25), 15)
            }
            bending = setTimeout(() => bend(0), 15)
          }
          return line.send(told(0x0e, { ok }))
        }
        if (data[0] === 0x07) {
          note({ turned: message.orientation })
          if (world().stuck) return
          now.orientation = message.orientation
          return tellAll()
        }
        const ok = !shadowed && (refuses === undefined || message.type !== refuses)
        if (ok) note({ input: data[0], ...message })
        line.send(
          told(0x84, ok || !shadowed ? { ack, ok } : { ack, ok, error: "disconnected" }),
        )
      })
    })
  }
  return middleware
}
