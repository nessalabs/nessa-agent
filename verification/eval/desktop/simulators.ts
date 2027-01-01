import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import type { Page } from "playwright"
import { repoRoot } from "../src/capabilities.ts"

const STAND_IN = join(repoRoot, "crates/nessa-simulators-apple/tests/stand-in")
export const PHONE = "4F2E1B6A-0000-4000-8000-000000000001"

const quoted = (text: string) => `'${text.replaceAll("'", `'\\''`)}'`

export const filled = async (
  page: Page,
  width: number,
  height: number,
  color: string,
) => {
  const made = await page.evaluate(
    ([wide, high, paint]) => {
      const canvas = document.createElement("canvas")
      canvas.width = wide
      canvas.height = high
      const pen = canvas.getContext("2d")
      if (!pen) throw new Error("nothing to draw with")
      pen.fillStyle = paint
      pen.fillRect(0, 0, wide, high)
      return canvas.toDataURL("image/jpeg", 1).split(",")[1] ?? ""
    },
    [width, height, color] as const,
  )
  return Buffer.from(made, "base64")
}

export function standInPhone(name = "iPhone 17", { takesOwnHand = false } = {}) {
  const folder = mkdtempSync(join(tmpdir(), "nessa-phones-"))
  const phone = {
    udid: PHONE,
    name,
    deviceTypeIdentifier: name.replaceAll(" ", "-"),
    state: "Shutdown",
    isAvailable: true,
  }
  const devices = { "com.apple.CoreSimulator.SimRuntime.iOS-26-2": [phone] }
  writeFileSync(
    join(folder, "devices.json"),
    JSON.stringify({ devices, hand: takesOwnHand }),
  )
  if (name === "iPhone Duo")
    writeFileSync(join(folder, "screen.json"), JSON.stringify({ folds: true }))
  const program = (name: string, runs: readonly string[]) => {
    const path = join(folder, name)
    const world = `NESSA_STAND_IN_PHONES=${quoted(folder)}`
    const line = `${world} exec ${runs.map(quoted).join(" ")} "$@"`
    writeFileSync(path, `#!/bin/sh\n${line}\n`, { mode: 0o700 })
    return path
  }
  return {
    env: {
      NESSA_SIMULATORS_XCRUN: program("xcrun", [
        process.execPath,
        join(STAND_IN, "xcrun.mjs"),
      ]),
      NESSA_SIMULATORS_XCODE: join(STAND_IN, "Xcode"),
      NESSA_SIMULATORS_NODE: program("node", [process.execPath]),
      NESSA_SIMULATORS_SERVE_SIM: join(STAND_IN, "serve-sim"),
    },
    shows: (picture: Uint8Array) => writeFileSync(join(folder, "picture.jpg"), picture),
    showsInside: (picture: Uint8Array) =>
      writeFileSync(join(folder, "inner.jpg"), picture),
    losesTouch: () => {
      const screen = join(folder, "screen.json")
      const now = existsSync(screen) ? JSON.parse(readFileSync(screen, "utf8")) : {}
      writeFileSync(screen, JSON.stringify({ ...now, shadowed: true }))
    },
    did: () =>
      readFileSync(join(folder, `${PHONE}.log`), "utf8")
        .trim()
        .split("\n")
        .map((line) => JSON.parse(line) as Readonly<Record<string, unknown>>)
        .filter((line) => !("opened" in line)),
    remove: () => rmSync(folder, { recursive: true, force: true }),
  }
}
