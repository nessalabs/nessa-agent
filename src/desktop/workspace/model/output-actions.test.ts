import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import {
  appIdFor,
  INSTALL_PAGE_MAX_BYTES,
  installablePage,
  outputActions,
  type OutputHost,
} from "./output-actions"
import {
  isPinned,
  keptPins,
  MAX_OUTPUT_PINS,
  parsePins,
  pinOutput,
  serializePins,
  unpinOutput,
  type OutputPin,
} from "./output-pins"

const names = ["page.html", "PAGE.HTM", "notes.md", "chart.svg", "html", ".html"]
const types = ["text/html", "text/html; charset=utf-8", "text/markdown", "image/svg+xml"]
const sizes = [0, 1, INSTALL_PAGE_MAX_BYTES, INSTALL_PAGE_MAX_BYTES + 1]
const flags = [false, true]
const hosts: OutputHost[] = flags.flatMap((openWindow) =>
  flags.flatMap((installApp) =>
    flags.flatMap((pin) =>
      flags.map((del) => ({ openWindow, installApp, pin, delete: del })),
    ),
  ),
)

describe("the Outputs menu", () => {
  it("offers each action only where it works, in the mock's order, with no empty group", () => {
    const order = ["openWindow", "pin", "installApp", "refresh", "delete"]
    for (const host of hosts)
      for (const name of names)
        for (const mimeType of types)
          for (const size of sizes) {
            const file = { name, mimeType, size }
            const groups = outputActions(file, host)
            const flat = groups.flat()
            expect(groups.every((group) => group.length > 0)).toBe(true)
            expect(flat.indexOf("refresh")).toBeGreaterThanOrEqual(0)
            expect([...flat].sort((a, b) => order.indexOf(a) - order.indexOf(b))).toEqual(
              flat,
            )
            expect(flat.includes("openWindow")).toBe(host.openWindow)
            expect(flat.includes("pin")).toBe(host.pin)
            expect(flat.includes("delete")).toBe(host.delete)
            expect(flat.includes("installApp")).toBe(
              host.installApp && installablePage(file),
            )
            if (flat.includes("delete"))
              expect(groups[groups.length - 1]).toEqual(["delete"])
          }
  })

  it("installs only an HTML page that fits one install", () => {
    for (const name of names)
      for (const mimeType of types)
        for (const size of sizes) {
          const html =
            /\.html?$/i.test(name) &&
            !name.startsWith(".") &&
            mimeType.startsWith("text/html")
          expect(installablePage({ name, mimeType, size })).toBe(
            html && size > 0 && size <= INSTALL_PAGE_MAX_BYTES,
          )
        }
  })

  it("offers a page only up to the size the gateway's page starter takes", () => {
    const source = readFileSync(
      new URL(
        "../../../../crates/nessa-app-package/src/infrastructure/inline.rs",
        import.meta.url,
      ),
      "utf8",
    )
    const bound = /MAX_INLINE_PAGE_BYTES: usize = (\d+) \* 1024;/.exec(source)
    expect(Number(bound?.[1]) * 1024).toBe(INSTALL_PAGE_MAX_BYTES)
  })

  it("offers only Refresh with no file open", () => {
    for (const host of hosts)
      expect(outputActions(undefined, host)).toEqual([["refresh"]])
  })

  it("names an app from the file, as the gateway's app ids allow", () => {
    const valid = /^[a-z0-9][a-z0-9_-]*$/
    for (const name of [
      "Pane Sizes.html",
      "ünïcödé.html",
      "---.html",
      "nessa.html",
      "a".repeat(90) + ".html",
      ".html",
      "日本.html",
      "Release_Notes v2.htm",
    ]) {
      const id = appIdFor(name)
      expect(id).toMatch(valid)
      expect(id.length).toBeLessThanOrEqual(64)
      expect(id).not.toBe("nessa")
    }
    expect(appIdFor("Pane Sizes.html")).toBe("pane-sizes")
  })
})

const file = (n: number) => ({
  name: `f${n % 3}.html`,
  digest: `d${n % 2}`,
  mimeType: "text/html",
  size: n,
})

describe("pins", () => {
  it("pin and unpin are idempotent inverses, bounded, and keep one pin per file", () => {
    const sessions = ["a", "b"]
    let pins: readonly OutputPin[] = []
    for (let step = 0; step < 200; step += 1) {
      const sessionId = sessions[step % 2]
      const target = file(step % 7)
      const before = pins
      if (step % 5 === 0) {
        pins = unpinOutput(pins, sessionId, target)
        expect(isPinned(pins, sessionId, target)).toBe(false)
        expect(unpinOutput(pins, sessionId, target)).toBe(pins)
      } else {
        pins = pinOutput(pins, sessionId, target)
        expect(isPinned(pins, sessionId, target)).toBe(true)
        expect(pinOutput(pins, sessionId, target)).toBe(pins)
      }
      expect(pins.length).toBeLessThanOrEqual(MAX_OUTPUT_PINS)
      const keys = pins.map((pin) => `${pin.sessionId}|${pin.digest}|${pin.name}`)
      expect(new Set(keys).size).toBe(keys.length)
      if (before !== pins) expect(parsePins(serializePins(pins))).toEqual(pins)
    }
  })

  it("drops a pin only on evidence: its session removed, a newer version shown under its name, or a complete listing without it", () => {
    const pins = [
      pinOutput([], "a", file(0))[0],
      pinOutput([], "b", file(1))[0],
      pinOutput([], "c", file(2))[0],
    ]
    for (const removedA of flags)
      for (const listed of [
        undefined,
        "complete-with",
        "complete-without",
        "partial-without",
        "partial-replaced",
      ]) {
        const kept = keptPins(
          pins,
          (id) => removedA && id === "a",
          (id) => {
            if (id !== "b" || listed === undefined) return undefined
            const published =
              listed === "partial-replaced"
                ? [{ ...file(1), digest: "newer" }]
                : listed.endsWith("with") && !listed.endsWith("without")
                  ? [file(1)]
                  : []
            return {
              published,
              publishedTotal: listed.startsWith("partial") ? 5 : published.length,
            }
          },
        )
        expect(kept.some((pin) => pin.sessionId === "a")).toBe(!removedA)
        expect(kept.some((pin) => pin.sessionId === "b")).toBe(
          listed !== "complete-without" && listed !== "partial-replaced",
        )
        expect(kept.some((pin) => pin.sessionId === "c")).toBe(true)
        if (kept.length === pins.length) expect(kept).toBe(pins)
      }
  })

  it("reads back only well-formed pins from storage", () => {
    for (const text of [null, "", "{", "{}", "[1]", '[{"sessionId":""}]', "[null]"])
      expect(parsePins(text)).toEqual([])
    const good = {
      sessionId: "s",
      name: "a.html",
      digest: "d",
      mimeType: "text/html",
      size: 3,
    }
    expect(parsePins(JSON.stringify([good, good, { ...good, size: -1 }]))).toEqual([good])
  })
})
