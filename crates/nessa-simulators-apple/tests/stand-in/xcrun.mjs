#!/usr/bin/env node
import { appendFileSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import process from "node:process"

const folder = process.env.NESSA_STAND_IN_PHONES
const file = join(folder, "devices.json")
const read = () => JSON.parse(readFileSync(file, "utf8"))
const [tool, action, ...rest] = process.argv.slice(2)
appendFileSync(join(folder, "xcrun.log"), `${process.argv.slice(2).join(" ")}\n`)

const refuse = (words, code) => {
  process.stderr.write(`${words}\n`)
  process.exit(code)
}
const world = read()
if (world.noXcode) refuse('xcrun: error: unable to find utility "simctl"', 72)
if (tool !== "simctl") refuse(`xcrun: error: unable to find utility "${tool}"`, 72)

const phones = () => Object.values(read().devices).flat()
const set = (id, state) => {
  const now = read()
  for (const phone of Object.values(now.devices).flat())
    if (phone.udid === id) phone.state = state
  writeFileSync(file, JSON.stringify(now))
}
const id = rest.find((word) => !word.startsWith("-"))
const phone = phones().find(({ udid }) => udid === id)

if (world.stalls && (action === "boot" || action === "shutdown"))
  await new Promise((done) => setTimeout(done, 60_000))

if (action === "list") {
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
} else if (action === "shutdown") {
  if (phone.state === "Shutdown")
    refuse("Unable to shutdown device in current state: Shutdown", 149)
  set(id, "Shutdown")
}
