import { Buffer } from "node:buffer"
import { createHash } from "node:crypto"
import { readFileSync, writeFileSync } from "node:fs"
import process from "node:process"
import { fileURLToPath, URL } from "node:url"

import { format, resolveConfig } from "prettier"

import { bounds } from "../../src/generated/product.ts"

const at = (name) => fileURLToPath(new URL(name, import.meta.url))
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex")

const written = readFileSync(at("index.html"), "utf8")
const limit = /(const longestTitle = )\d+/
if (!limit.test(written)) throw new Error("the page has no longest title")
const page = Buffer.from(
  written.replace(limit, `$1${bounds.maxConversationRenameCharacters}`),
)
writeFileSync(at("index.html"), page)
const manifest = JSON.parse(readFileSync(at("manifest.json"), "utf8"))
manifest.assets = [
  { path: "index.html", sizeBytes: page.byteLength, sha256: sha256(page) },
]
const packed = await format(JSON.stringify(manifest), {
  ...(await resolveConfig(at("manifest.json"))),
  filepath: at("manifest.json"),
})
writeFileSync(at("manifest.json"), packed)

const shipped = fileURLToPath(
  new URL("../../../../crates/nessa-apps-core/src/shipped.rs", import.meta.url),
)
const list = readFileSync(shipped, "utf8")
const entry = /(app: "side-chat",\s+digest: ")[0-9a-f]{64}/
if (!entry.test(list)) throw new Error("side-chat is not in the shipped list")
writeFileSync(shipped, list.replace(entry, `$1${sha256(packed)}`))
process.stdout.write(`side-chat ${sha256(packed)}\n`)
