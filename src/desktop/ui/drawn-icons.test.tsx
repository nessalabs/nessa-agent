// @vitest-environment jsdom
import { renderToStaticMarkup } from "react-dom/server"
import { describe, expect, it } from "vitest"
import { MARKS } from "../../agents/vendors/marks"
import { TILE_SIDE, tileOf } from "../../agents/vendors/tiles"
import { libraryKinds } from "../workspace/model/artifact-library"
import { AppFace, hueOf, projectFace, tileSide } from "./app-face/app-face"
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

  it("[DRAWNICON-001|test|agent-without-a-logo-shows-its-initial] shows the initial of an agent with no logo", () => {
    for (const mark of [undefined, "quokka", "constructor"])
      expect(tileOf(mark).art).toBeNull()
    const quokka = drawn(<AgentArt agent="quokka" />)
    expect((quokka as SVGElement).style.width).toBe("100%")
    expect((quokka as SVGElement).style.height).toBe("100%")
    expect(quokka.querySelector("text")?.textContent).toBe("Q")
    expect(quokka.querySelector("[data-agent-logo]")).toBeNull()
  })

  it("draws every face as a square of one side", () => {
    for (const face of [
      { kind: "agent", agent: "codex" },
      { kind: "terminal" },
      { kind: "draft" },
      { kind: "newTab" },
      { kind: "site", icon: null },
      { kind: "app", name: "Notes" },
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
