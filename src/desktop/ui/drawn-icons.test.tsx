// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import { inflateSync } from "node:zlib"
import { renderToStaticMarkup } from "react-dom/server"
import { describe, expect, it } from "vitest"
import { MARKS } from "../../agents/vendors/marks"
import { TILE_SIDE, tileOf } from "../../agents/vendors/tiles"
import { libraryKinds } from "../workspace/model/artifact-library"
import { AppFace, hueOf, projectFace, tileSide } from "./app-face/app-face"
import { AppIcon } from "./app-face/app-icon"
import { AgentArt, placed } from "./app-face/agent-art"
import { fileKinds, FileGlyph } from "./file-glyph/file-glyph"
import { GlassFolder } from "./folder/glass-folder"
import { folderHue, ProjectFolder } from "./folder/project-folder"

function drawn(node: React.ReactElement): Element {
  const host = document.createElement("div")
  host.innerHTML = renderToStaticMarkup(node)
  const first = host.firstElementChild
  if (!first) throw new Error("nothing drawn")
  return first
}

function inkBox(file: string) {
  const png = readFileSync(file)
  const width = png.readUInt32BE(16)
  const height = png.readUInt32BE(20)
  expect([...png.subarray(24, 29)]).toEqual([8, 6, 0, 0, 0])
  const data: Buffer[] = []
  for (let at = 8; at < png.length; at += 12 + png.readUInt32BE(at))
    if (png.toString("latin1", at + 4, at + 8) === "IDAT")
      data.push(png.subarray(at + 8, at + 8 + png.readUInt32BE(at)))
  const raw = inflateSync(Buffer.concat(data))
  const stride = width * 4
  const pixels = new Uint8Array(stride * height)
  const byte = (row: number, column: number) =>
    row < 0 || column < 0 ? 0 : (pixels[row * stride + column] ?? 0)
  const columns: number[] = []
  const lines: number[] = []
  for (let y = 0; y < height; y += 1) {
    const start = y * (stride + 1)
    for (let x = 0; x < stride; x += 1) {
      const left = byte(y, x - 4)
      const up = byte(y - 1, x)
      const corner = byte(y - 1, x - 4)
      const guess = left + up - corner
      const toLeft = Math.abs(guess - left)
      const toUp = Math.abs(guess - up)
      const toCorner = Math.abs(guess - corner)
      const paeth =
        toLeft <= toUp && toLeft <= toCorner ? left : toUp <= toCorner ? up : corner
      const added = [0, left, up, (left + up) >> 1, paeth][raw[start] ?? 0] ?? 0
      pixels[y * stride + x] = (raw[start + 1 + x] ?? 0) + added
      if (x % 4 === 3 && byte(y, x) > 12) {
        columns.push((x - 3) / 4)
        lines.push(y)
      }
    }
  }
  return {
    middleX: (Math.min(...columns) + Math.max(...columns) + 1) / 2 / width,
    middleY: (Math.min(...lines) + Math.max(...lines) + 1) / 2 / height,
  }
}

const plainKinds = ["text", "other", "file"]

describe("agent tiles", () => {
  it("[DRAWNICON-001|test|agent-tiles-place-published-logos] centres each published logo, unaltered", () => {
    for (const mark of Object.keys(MARKS)) {
      const { art } = tileOf(mark)
      if (!art) throw new Error(`${mark} has no logo`)
      const [, tx, ty, scale, x, y] =
        /^translate\((\S+) (\S+)\) scale\((\S+)\) translate\((\S+) (\S+)\)$/
          .exec(placed(art))
          ?.map(Number) ?? []
      if (tx === undefined || ty === undefined || scale === undefined)
        throw new Error(`${mark} is not placed`)
      expect(tx + scale * (art.x + art.width / 2 + Number(x))).toBeCloseTo(TILE_SIDE / 2)
      expect(ty + scale * (art.y + art.height / 2 + Number(y))).toBeCloseTo(TILE_SIDE / 2)
      expect(Math.max(art.width, art.height) * scale).toBeCloseTo(art.size)
      expect(art.size).toBeLessThan(TILE_SIDE)
    }
    for (const mark of ["claude", "opencode", "kiro"]) {
      const { art } = tileOf(mark)
      expect(art && "path" in art ? art.path : null).toBe(MARKS[mark]?.path)
    }
  })

  it("[DRAWNICON-001|test|antigravity-picture-fills-its-box] has its ink in the middle of its picture", () => {
    const { middleX, middleY } = inkBox("src/agents/vendors/antigravity-colour.png")
    const { art } = tileOf("antigravity")
    const drawnSize = ((art?.size ?? 0) / TILE_SIDE) * 45
    expect(Math.abs(middleX - 0.5) * drawnSize).toBeLessThan(0.25)
    expect(Math.abs(middleY - 0.5) * drawnSize).toBeLessThan(0.25)
  })

  it("[DRAWNICON-001|test|agent-without-a-logo-shows-its-initial] shows the initial of an agent with no logo", () => {
    for (const mark of [undefined, "quokka", "constructor"])
      expect(tileOf(mark).art).toBeNull()
    const quokka = drawn(<AgentArt agent="quokka" />)
    expect((quokka as SVGElement).style.width).toBe("100%")
    expect((quokka as SVGElement).style.height).toBe("100%")
    expect(quokka.querySelector("text")?.textContent).toBe("Q")
    expect(quokka.querySelector("[data-agent-logo]")).toBeNull()
  })

  it("[DRAWNICON-005|test|named-apps-have-their-own-icon] draws an app Nessa has an icon for, and a letter for any other", () => {
    const shown = (appId: string) =>
      drawn(<AppFace face={{ kind: "app", appId, name: appId }} size={16} />)
    const icons = ["student-workspace", "experiments", "imessage"].map((appId) => {
      const tile = shown(appId)
      expect(tile.getAttribute("data-face")).toBe("glyph")
      expect(tile.textContent).toBe("")
      const bare = drawn(<AppIcon appId={appId} name={appId} />)
      expect(bare.innerHTML).toBe(tile.querySelector("svg")?.innerHTML)
      return bare.innerHTML
    })
    expect(new Set(icons).size).toBe(3)
    for (const appId of ["notes", "constructor"]) {
      expect(shown(appId).getAttribute("data-face")).toBe("monogram")
      expect(drawn(<AppIcon appId={appId} name={appId} />).textContent).toBe(
        appId.slice(0, 1).toUpperCase(),
      )
    }
  })

  it("draws every face as a square of one side", () => {
    for (const face of [
      { kind: "agent", agent: "codex" },
      { kind: "terminal" },
      { kind: "draft" },
      { kind: "newTab" },
      { kind: "site", icon: null },
      { kind: "app", appId: "notes", name: "Notes" },
      { kind: "app", appId: "student-workspace", name: "Student workspace" },
      projectFace("one", "One"),
    ] as const) {
      const tile = drawn(<AppFace face={face} size={16} />) as HTMLElement
      expect([tile.style.width, tile.style.height]).toEqual([
        `${tileSide(16)}px`,
        `${tileSide(16)}px`,
      ])
    }
  })
})

describe("file icons", () => {
  it("[DRAWNICON-002|test|every-file-kind-is-told-apart] gives each kind its own symbol and colour", () => {
    expect(Object.keys(fileKinds).sort()).toEqual([...libraryKinds, "file"].sort())
    const inks = libraryKinds.map(
      (kind) =>
        drawn(<FileGlyph kind={kind} />).querySelector("[data-file-ink]")?.innerHTML,
    )
    expect(inks.every(Boolean)).toBe(true)
    expect(new Set(inks).size).toBe(libraryKinds.length)
    const coloured = libraryKinds.filter((kind) => !plainKinds.includes(kind))
    expect(new Set(coloured.map((kind) => fileKinds[kind].hue)).size).toBe(
      coloured.length,
    )
    for (const kind of plainKinds)
      expect(fileKinds[kind as "text"].chroma).toBeLessThan(0.03)
    for (const kind of coloured) expect(fileKinds[kind].chroma).toBeGreaterThan(0.1)
  })
})

describe("folders", () => {
  const hue = (folder: Element) =>
    (folder as SVGElement).style.getPropertyValue("--folder-hue")

  it("[DRAWNICON-003|test|folder-glows-in-the-project-hue] glows in the project’s hue, or not at all", () => {
    const folder = drawn(<ProjectFolder id="one" name="Release notes" />)
    expect(hue(folder)).toBe(String(hueOf("Release notes")))
    expect(folder.hasAttribute("data-neutral")).toBe(false)
    expect(folderHue({ src: "data:,", hue: 40 }, "Release notes")).toBe(40)
    expect(folderHue({ src: "data:,", hue: null }, "Release notes")).toBeNull()
    expect(folderHue({ src: null, hue: null }, "Release notes")).toBe(
      hueOf("Release notes"),
    )
    expect(drawn(<GlassFolder hue={null} />).hasAttribute("data-neutral")).toBe(true)
    expect(hue(drawn(<GlassFolder hue={0} />))).toBe("0")
  })
})
