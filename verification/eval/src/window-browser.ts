import { renameSync, writeFileSync } from "node:fs"
import { chromium, webkit } from "playwright"

const [engine, endpointFile, executablePath] = process.argv.slice(2)
if (
  (engine !== "chromium" && engine !== "webkit") ||
  endpointFile === undefined ||
  executablePath === undefined
) {
  process.stderr.write(
    "usage: window-browser.ts <chromium|webkit> <endpoint file> <browser executable>\n",
  )
  process.exit(2)
}

const type = engine === "chromium" ? chromium : webkit
const server = await type.launchServer({
  headless: true,
  executablePath,
  env: process.env,
})
writeFileSync(`${endpointFile}.part`, `${process.pid}\n${server.wsEndpoint()}\n`)
renameSync(`${endpointFile}.part`, endpointFile)

let closing = false
const close = () => {
  if (closing) return
  closing = true
  server.close().then(
    () => process.exit(0),
    (error: unknown) => {
      process.stderr.write(`${String(error)}\n`)
      process.exit(1)
    },
  )
}
process.on("SIGTERM", close)
process.on("SIGINT", close)
