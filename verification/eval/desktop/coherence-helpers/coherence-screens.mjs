import { readdirSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

const screensDir = join(dirname(fileURLToPath(import.meta.url)), "screens")
const modules = await Promise.all(
  readdirSync(screensDir)
    .filter((name) => name.endsWith(".mjs"))
    .sort()
    .map((name) => import(pathToFileURL(join(screensDir, name)).href)),
)

export const screens = modules.flatMap((mod) => mod.screens ?? [])
