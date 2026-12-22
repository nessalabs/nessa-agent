import { Buffer } from "node:buffer"
import process from "node:process"
import { URL } from "node:url"
import {
  copyFileSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs"
const [built, out] = process.argv.slice(2)
mkdirSync(out, { recursive: true })
const assets = readdirSync(`${built}/assets`)
const one = (start, end) =>
  readFileSync(
    `${built}/assets/${assets.find((name) => name.startsWith(start) && name.endsWith(end))}`,
    "utf8",
  )
const icon = `data:image/svg+xml;base64,${Buffer.from(one("nessa-icon-", ".svg")).toString("base64")}`
const script = one("desktop-", ".js")
  .replace(/["'`]\/assets\/nessa-icon-[\w-]+\.svg["'`]/g, JSON.stringify(icon))
  .replaceAll("</script", "<\\/script")
const style = one("style-", ".css").replaceAll("</style", "<\\/style")
const page = `<!doctype html><html lang="en" class="dark"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Nessa</title><style>${style}</style></head><body><div id="root"></div><script type="module">${script}</script></body></html>`
writeFileSync(`${out}/app.html`, page)
copyFileSync(new URL("./shell.html", import.meta.url), `${out}/index.html`)
