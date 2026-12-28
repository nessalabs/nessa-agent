import { createHash } from "node:crypto"
import { readFileSync, readdirSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"

export function digestOf(version, files) {
  const hash = createHash("sha256").update(`${version}\0`)
  for (const name of Object.keys(files).sort()) {
    const bytes = Buffer.from(files[name])
    hash.update(`${name}\0${bytes.length}\0`).update(bytes)
  }
  return `sha256:${hash.digest("hex")}`
}

export function copyProblem(directory) {
  const contract = JSON.parse(readFileSync(join(directory, "contract.json"), "utf8"))
  const names = readdirSync(directory).filter((name) => name !== "contract.json")
  const files = Object.fromEntries(names.map((name) => [name, readFileSync(join(directory, name))]))
  return digestOf(contract.version, files) === contract.digest
    ? null
    : `This copy of the Nessa Cloud contract ${contract.version} was changed by hand. Copy it again from nessa-pages.`
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const problem = copyProblem(dirname(fileURLToPath(import.meta.url)))
  if (problem) {
    console.error(problem)
    process.exit(1)
  }
}
