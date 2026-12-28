import { Buffer } from "node:buffer"
import { createHash } from "node:crypto"
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, resolve } from "node:path"
import process from "node:process"
import { fileURLToPath } from "node:url"

import { format, resolveConfig } from "prettier"
import { build } from "vite"

const client = dirname(fileURLToPath(import.meta.url))
const examples = resolve(client, "examples")
const shipped = resolve(client, "../../crates/nessa-apps-core/src/shipped.rs")
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex")

export async function buildPage(name) {
  const example = resolve(examples, name)
  const outDir = mkdtempSync(resolve(tmpdir(), `${name}-`))
  try {
    await build({
      configFile: resolve(example, "app/vite.config.ts"),
      logLevel: "warn",
      build: { outDir, emptyOutDir: true },
    })
    const assets = resolve(outDir, "assets")
    const files = readdirSync(assets)
    const read = (suffix) =>
      files
        .filter((file) => file.endsWith(suffix))
        .map((file) => readFileSync(resolve(assets, file), "utf8"))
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
    manifest.assets = [
      { path: "index.html", sizeBytes: bytes.byteLength, sha256: sha256(bytes) },
    ]
    const style = await resolveConfig(manifestPath)
    const packed = await format(JSON.stringify(manifest), {
      ...style,
      filepath: manifestPath,
    })
    writeFileSync(manifestPath, packed)

    const list = readFileSync(shipped, "utf8")
    const entry = new RegExp(`(app: "${name}",\\s+digest: ")[0-9a-f]{64}`)
    if (!entry.test(list)) throw new Error(`${name} is not in the shipped list`)
    writeFileSync(shipped, list.replace(entry, `$1${sha256(packed)}`))
    process.stdout.write(`${name} ${bytes.byteLength} bytes\n`)
  } finally {
    rmSync(outDir, { recursive: true, force: true })
  }
}
