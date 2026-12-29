import { build, type Rollup } from "vite"
import { describe, expect, it } from "vitest"
import { holdLateStyles, lateStyles } from "./late-styles"

const files: Readonly<Record<string, string>> = {
  "virtual:entry": 'export const open = () => import("virtual:late")',
  "virtual:late": 'import "virtual:late.css"\nexport const shown = 1',
  "virtual:late.css": ".late { color: red }",
}

async function built(): Promise<string> {
  const output = (await build({
    configFile: false,
    logLevel: "silent",
    plugins: [
      {
        name: "files",
        resolveId: (id) => (Object.hasOwn(files, id) ? id : undefined),
        load: (id) => files[id],
      },
      lateStyles(),
    ],
    build: {
      write: false,
      minify: false,
      rollupOptions: { input: "virtual:entry", preserveEntrySignatures: "strict" },
    },
  })) as Rollup.RollupOutput
  return output.output.map((each) => (each.type === "chunk" ? each.code : "")).join("\n")
}

describe("late styles", () => {
  it("load without holding the page's layout, in the helper this Vite ships", async () => {
    const code = await built()
    expect(code).toContain('link.media = "not all"')
    expect(code).toContain('link.sheet.media.mediaText = "all"')
  })

  it("stop the build when Vite's helper changes shape", () => {
    expect(() => holdLateStyles("const link = other()")).toThrow("no longer has")
  })
})
