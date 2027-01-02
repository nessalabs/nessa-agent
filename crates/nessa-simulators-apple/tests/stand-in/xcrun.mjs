#!/usr/bin/env node
import {
  appendFileSync,
  existsSync,
  readFileSync,
  renameSync,
  writeFileSync,
} from "node:fs"
import { join } from "node:path"
import process from "node:process"
import { createInterface } from "node:readline"

const folder = process.env.NESSA_STAND_IN_PHONES
const file = join(folder, "devices.json")
const read = () => JSON.parse(readFileSync(file, "utf8"))
const write = (now) => {
  const next = `${file}.${process.pid}`
  writeFileSync(next, JSON.stringify(now))
  renameSync(next, file)
}
const [tool, action, ...rest] = process.argv.slice(2)
appendFileSync(join(folder, "xcrun.log"), `${process.argv.slice(2).join(" ")}\n`)

const refuse = (words, code) => {
  process.stderr.write(`${words}\n`)
  process.exit(code)
}
const world = read()
const models = [
  ["iPhone-16", "iPhone 16", "iPhone", 18],
  ["iPhone-17-Pro-Max", "iPhone 17 Pro Max", "iPhone", 26],
  ["iPhone-17", "iPhone 17", "iPhone", 26],
  ["iPhone-Air", "iPhone Air", "iPhone", 26],
  ["iPad-Pro", "iPad Pro", "iPad", 26],
  ["iPhone-19", "iPhone 19", "iPhone", 27],
  ["iPhone-Duo", "iPhone Duo", "iPhone", 27],
].map(([identifier, name, productFamily, minRuntimeVersion]) => ({
  identifier,
  name,
  productFamily,
  minRuntimeVersion: minRuntimeVersion * 65536,
  bundlePath: join(import.meta.dirname, "DeviceTypes", `${name}.simdevicetype`),
}))
const runtime = (version) => ({
  identifier: `com.apple.CoreSimulator.SimRuntime.iOS-${version}`,
  isAvailable: true,
  supportedDeviceTypes: models
    .filter(({ name }) => name !== "iPhone 19" && name !== "iPhone Duo")
    .map(({ minRuntimeVersion: _, ...model }) => model),
})
if (world.noXcode) refuse('xcrun: error: unable to find utility "simctl"', 72)
if (world.notAgreedTo) refuse("You have not agreed to the Xcode license agreements.", 69)
appendFileSync(join(folder, "xcode.log"), `${process.env.DEVELOPER_DIR}\n`)

if (tool === "--sdk") {
  if (!world.hand) refuse("clang: error: no such SDK", 1)
  writeFileSync(rest[rest.indexOf("-o") + 1], "hand")
  process.exit(0)
}
if (tool === "xcodebuild" && action === "-checkFirstLaunchStatus")
  process.exit(world.neverOpened ? 1 : 0)
if (tool === "xcodebuild" && action === "-downloadPlatform") {
  appendFileSync(join(folder, "download.log"), `${process.pid}\n`)
  process.stdout.write("Finding content...\n")
  if (world.noDownload) {
    process.stdout.write("iOS 26.2 is not available for download.\n")
    process.exit(70)
  }
  process.stdout.write(
    "Downloading iOS 26.2 Simulator (23C54): 12.9% (1.1 GB of 8.4 GB)\r",
  )
  await new Promise((done) => setTimeout(done, world.downloadMs ?? 0))
  const now = read()
  now.runtimes = [runtime("26-2")]
  write(now)
  process.exit(0)
}
if (tool === "sips") {
  const said = (name) => rest[rest.indexOf(name) + 1]
  const [side, quality] = [Number(said("-Z")), Number(said("formatOptions"))]
  const bytes = Math.round((side * quality * (world.pictureBytes ?? 60_000)) / 60_000)
  const jpeg = Buffer.alloc(Math.max(bytes, 4), readFileSync(said(said("-Z"))))
  jpeg.set([0xff, 0xd8, 0xff])
  writeFileSync(said("--out"), jpeg)
  process.exit(0)
}
if (tool !== "simctl") refuse(`xcrun: error: unable to find utility "${tool}"`, 72)

const phones = () => Object.values(read().devices).flat()
const set = (id, state) => {
  const now = read()
  for (const phone of Object.values(now.devices).flat())
    if (phone.udid === id) phone.state = state
  write(now)
}
const picture = (isStart) => {
  const [wide, high] = [80, 160]
  const bmp = Buffer.alloc(54 + wide * high * 4)
  bmp.write("BM")
  bmp.writeInt32LE(54, 10)
  bmp.writeInt32LE(wide, 18)
  bmp.writeInt32LE(-high, 22)
  bmp.writeUInt16LE(32, 28)
  if (!isStart) for (let at = 54; at < bmp.length; at++) bmp[at] = (at / 400) % 256
  return bmp
}
const id = rest.find((word) => !word.startsWith("-"))
const phone = phones().find(({ udid }) => udid === id)

if (world.stalls && (action === "boot" || action === "shutdown"))
  await new Promise((done) => setTimeout(done, 60_000))

if (action === "list" && rest[0] === "runtimes") {
  process.stdout.write(JSON.stringify({ runtimes: world.runtimes ?? [] }))
} else if (action === "list" && rest[0] === "devicetypes") {
  process.stdout.write(JSON.stringify({ devicetypes: models }))
} else if (action === "create") {
  const [name, , system] = rest
  const now = read()
  now.devices[system] = [
    {
      udid: "4F2E1B6A-0000-4000-8000-0000000000AA",
      name,
      state: "Shutdown",
      isAvailable: true,
    },
  ]
  write(now)
  await new Promise((done) => setTimeout(done, world.createMs ?? 0))
} else if (action === "list") {
  if (world.listFails) refuse("CoreSimulatorService connection became invalid", 1)
  process.stdout.write(JSON.stringify({ devices: world.devices }))
} else if (!phone) {
  refuse(`Invalid device: ${id}`, 148)
} else if (action === "boot") {
  if (phone.state !== "Shutdown") refuse("Unable to boot device in current state", 149)
  if (world.bootFails) refuse("The device would not start", 1)
  set(id, "Booting")
} else if (action === "bootstatus") {
  await new Promise((done) => setTimeout(done, world.bootMs ?? 20))
  if (phones().find(({ udid }) => udid === id).state === "Shutdown")
    refuse("The device was turned off", 1)
  set(id, "Booted")
} else if (action === "spawn") {
  const inside = rest.slice(1).join(" ")
  if (/\/hand-\w+$/.test(inside)) {
    if (world.hand !== true) {
      process.stdout.write(`${world.hand}\n`)
      process.exit(1)
    }
    process.stdout.write("READY 1:1398x2034 3:2007x2853\n")
    for await (const line of createInterface({ input: process.stdin })) {
      const log = join(folder, `${id}.log`)
      appendFileSync(log, `${JSON.stringify({ hand: line })}\n`)
      process.stdout.write("OK\n")
    }
    process.exit(0)
  }
  if (world.kickHangs && inside.includes("kickstart"))
    await new Promise((done) => setTimeout(done, 60_000))
  if (world.kickFails && inside.includes("kickstart"))
    refuse("The operation couldn’t be completed.", 1)
  const screenFile = join(folder, "screen.json")
  const screen = existsSync(screenFile)
    ? JSON.parse(readFileSync(screenFile, "utf8"))
    : {}
  const log = readFileSync(join(folder, "xcrun.log"), "utf8")
  const [, ...restarts] = log.split("kickstart")
  const lists = restarts.at(-1)?.split("launchctl list").length ?? 0
  const home = 41 + restarts.length - (restarts.length > 0 && lists <= 3 ? 1 : 0)
  const reader = log.includes("SIGTERM") ? 52 : 51
  if (world.lostAfter && restarts.length > 0 && inside.startsWith("notifyutil -g"))
    refuse("The phone said nothing.", 1)
  if (inside.startsWith("notifyutil -g"))
    process.stdout.write(
      `${inside.split(" ").at(-1)} ${screen.shadowed && !screen.said ? 1 : 0}\n`,
    )
  if (inside.startsWith("notifyutil -s"))
    writeFileSync(screenFile, JSON.stringify({ ...screen, said: true }))
  if (inside === "launchctl list")
    process.stdout.write(
      [
        "PID\tStatus\tLabel",
        `${home}\t0\tcom.apple.SpringBoard`,
        `${reader}\t0\tcom.apple.AccessibilityUIServer`,
      ].join("\n"),
    )
  if (inside.startsWith("launchctl kickstart")) {
    const { shadowed: _, said: __, ...rest } = screen
    const now = world.takenAgain ? { ...rest, shadowed: true } : rest
    writeFileSync(screenFile, JSON.stringify(now))
  }
} else if (action === "ui") {
  if (phone.state === "Shutdown") refuse("Unable to change the look", 1)
  const [, part, to] = rest
  if (to !== undefined && to === world.noLook) refuse("Could not change the look", 1)
  const now = read()
  const looks = (now.looks ??= {})
  const look = (looks[id] ??= { appearance: "light", content_size: "large" })
  if (to === undefined) process.stdout.write(`${look[part]}\n`)
  else {
    look[part] = to
    write(now)
  }
} else if (action === "io") {
  const asked =
    readFileSync(join(folder, "xcrun.log"), "utf8").split("simctl io ").length - 1
  if (phone.state === "Shutdown") refuse("Unable to take a picture", 1)
  if (world.twoScreens && !rest.includes("--display=1"))
    refuse("Cannot choose between 2 displays. Pick one with --display.", 1)
  if (asked <= (world.picturesFail ?? 0)) refuse("Unable to take a picture", 1)
  writeFileSync(rest.at(-1), picture(asked <= (world.startPictures ?? 0)))
} else if (action === "shutdown") {
  if (phone.state === "Shutdown")
    refuse("Unable to shutdown device in current state: Shutdown", 149)
  set(id, "Shutdown")
}
