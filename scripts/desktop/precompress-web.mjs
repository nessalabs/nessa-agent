import { execFileSync } from "node:child_process"
import { lstatSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { availableParallelism } from "node:os"
import { extname, join } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"
import { promisify } from "node:util"
import { brotliCompress, constants, gzip } from "node:zlib"

const compressBrotli = promisify(brotliCompress)
const compressGzip = promisify(gzip)

export const compressible = new Set([
  ".css",
  ".html",
  ".js",
  ".json",
  ".map",
  ".mjs",
  ".otf",
  ".svg",
  ".ttf",
  ".txt",
  ".wasm",
])

export const smallestCompressed = 1024

export const codings = [
  {
    suffix: ".br",
    compress: (bytes) =>
      compressBrotli(bytes, {
        params: {
          [constants.BROTLI_PARAM_QUALITY]: constants.BROTLI_MAX_QUALITY,
          [constants.BROTLI_PARAM_SIZE_HINT]: bytes.length,
        },
      }),
  },
  { suffix: ".gz", compress: (bytes) => compressGzip(bytes, { level: 9 }) },
]

export async function precompressAssets(directory) {
  const names = readdirSync(directory).filter((name) =>
    lstatSync(join(directory, name)).isFile(),
  )
  const listed = new Set(names)
  const isCopy = (name) =>
    codings.some(
      ({ suffix }) => name.endsWith(suffix) && listed.has(name.slice(0, -suffix.length)),
    )
  for (const name of names.filter(isCopy)) rmSync(join(directory, name))
  const plain = names.filter(
    (name) => !isCopy(name) && compressible.has(extname(name).toLowerCase()),
  )
  const written = []
  let next = 0
  const worker = async () => {
    while (next < plain.length) {
      const name = plain[next++]
      const bytes = readFileSync(join(directory, name))
      if (bytes.length < smallestCompressed) continue
      for (const { suffix, compress } of codings) {
        const copy = await compress(bytes)
        if (copy.length >= bytes.length) continue
        writeFileSync(join(directory, name + suffix), copy)
        written.push(name + suffix)
      }
    }
  }
  await Promise.all(Array.from({ length: availableParallelism() }, worker))
  return written.sort()
}

export function precompressAssetsSync(directory) {
  const printed = execFileSync(
    process.execPath,
    [fileURLToPath(import.meta.url), directory],
    {
      encoding: "utf8",
    },
  )
  return JSON.parse(printed)
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const directory = process.argv[2]
  if (!directory) throw new Error("Usage: precompress-web.mjs <assets directory>")
  process.stdout.write(`${JSON.stringify(await precompressAssets(directory))}\n`)
}
