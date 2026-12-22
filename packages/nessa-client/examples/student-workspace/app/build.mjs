import { Buffer } from "node:buffer"
import { createHash } from "node:crypto"
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, resolve } from "node:path"
import process from "node:process"
import { fileURLToPath } from "node:url"

import { format, resolveConfig } from "prettier"
import { build } from "vite"

const here = dirname(fileURLToPath(import.meta.url))
const example = resolve(here, "..")
const outDir = mkdtempSync(resolve(tmpdir(), "student-workspace-"))

try {
  await build({
    configFile: resolve(here, "vite.config.ts"),
    logLevel: "warn",
    build: { outDir, emptyOutDir: true },
  })
  const assets = resolve(outDir, "assets")
  const files = readdirSync(assets)
  const read = (suffix) =>
    files
      .filter((name) => name.endsWith(suffix))
      .map((name) => readFileSync(resolve(assets, name), "utf8"))
      .join("\n")
  const css = read(".css")
  const js = read(".js").replace(/<\/script/gi, "<\\/script")
  const html = readFileSync(resolve(outDir, "index.html"), "utf8")
    .replace(/<script[^>]*src="[^"]*"[^>]*><\/script>\s*/g, "")
    .replace(/<link rel="stylesheet"[^>]*>\s*/g, "")
    .replace("</head>", () => `<style>${css}</style>\n</head>`)
    .replace("</body>", () => `<script>${js}</script>\n</body>`)
  const bytes = Buffer.from(html, "utf8")
  writeFileSync(resolve(example, "index.html"), bytes)

  const manifestPath = resolve(example, "manifest.json")
  const manifest = JSON.parse(readFileSync(manifestPath, "utf8"))
  manifest.assets = manifest.assets.map((asset) =>
    asset.path === manifest.entrypoint
      ? {
          ...asset,
          sizeBytes: bytes.byteLength,
          sha256: createHash("sha256").update(bytes).digest("hex"),
        }
      : asset,
  )
  const style = await resolveConfig(manifestPath)
  writeFileSync(
    manifestPath,
    await format(JSON.stringify(manifest), { ...style, filepath: manifestPath }),
  )
  process.stdout.write(`index.html ${bytes.byteLength} bytes\n`)
} finally {
  rmSync(outDir, { recursive: true, force: true })
}
