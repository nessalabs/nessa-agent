import { Buffer } from "node:buffer"
import process from "node:process"
import { readdirSync, readFileSync, writeFileSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"

const here = dirname(fileURLToPath(import.meta.url))
const dist = resolve(here, "dist")
const assets = resolve(dist, "assets")
const files = readdirSync(assets)
const js = files
  .filter((name) => name.endsWith(".js"))
  .map((name) => readFileSync(resolve(assets, name), "utf8"))
const css = files
  .filter((name) => name.endsWith(".css"))
  .map((name) => readFileSync(resolve(assets, name), "utf8"))
let html = readFileSync(resolve(dist, "index.html"), "utf8")
html = html.replace(/<script[^>]*src="[^"]*"[^>]*><\/script>\s*/g, "")
html = html.replace(/<link rel="stylesheet"[^>]*>\s*/g, "")
const safeJs = js.join("\n").replace(/<\/script/gi, "<\\/script")
html = html.replace("</head>", () => `<style>${css.join("\n")}</style>\n</head>`)
html = html.replace("</body>", () => `<script>${safeJs}</script>\n</body>`)
const out = process.argv[2] ?? resolve(dist, "student-workspace.html")
writeFileSync(out, html)
process.stdout.write(`${out} ${Buffer.byteLength(html)} bytes\n`)
