import { execFileSync } from "node:child_process"
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { productOutputs } from "../product-protocol/outputs.mjs"

const directory = "protocol/product"
const samples = { ConversationView: "samples/conversation-read.json" }
const parts = {
  manifest: "manifest.json",
  schema: "v1.json",
  fixtures: "fixtures.json",
  hints: "surface-hints.json",
  exclusions: "surface-exclusions.json",
}

const contractPaths = [...Object.values(parts), ...Object.values(samples)].map((file) =>
  join(directory, file),
)
const isText = (file) =>
  /\.(rs|tsx?|mjs|js|json|md|cedar|html|swift|sh|py|toml)$/.test(file)

const readJson = (root, file) => JSON.parse(readFileSync(join(root, file), "utf8"))

export function readContract(root) {
  const contract = Object.fromEntries(
    Object.entries(parts).map(([part, file]) => [
      part,
      readJson(root, join(directory, file)),
    ]),
  )
  contract.samples = Object.fromEntries(
    Object.entries(samples).map(([type, file]) => [
      type,
      readJson(root, join(directory, file)),
    ]),
  )
  return contract
}

export function contractFiles(contract) {
  const text = (value) => `${JSON.stringify(value, null, 2)}\n`
  return new Map([
    ...Object.entries(parts).map(([part, file]) => [
      join(directory, file),
      text(contract[part]),
    ]),
    ...Object.entries(samples).map(([type, file]) => [
      join(directory, file),
      text(contract.samples[type]),
    ]),
  ])
}

const git = (root, args) =>
  execFileSync("git", args, { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 })

export function readTable(root, from) {
  if (!from) return readJson(root, join(directory, "names.json"))
  return JSON.parse(
    from.endsWith(".json")
      ? readFileSync(from, "utf8")
      : git(root, ["show", `${from}:${directory}/names.json`]),
  )
}

export function changedFiles(root) {
  return git(root, ["status", "--porcelain"]).trim()
}

export function writeFiles(root, files) {
  for (const [file, text] of files) {
    mkdirSync(dirname(join(root, file)), { recursive: true })
    writeFileSync(join(root, file), text)
  }
}

export function formatFiles(root, files) {
  const format = (program, args, pattern) => {
    const chosen = files.filter((file) => pattern.test(file))
    if (chosen.length)
      execFileSync(program, [...args, ...chosen], { cwd: root, stdio: "inherit" })
  }
  format("npx", ["prettier", "--write", "--log-level", "warn"], /\.(tsx?|mjs|json)$/)
  format("rustfmt", ["--edition", "2021"], /\.rs$/)
}

const generator = "scripts/generate-product-protocol.mjs"
const generatorParts = "scripts/product-protocol"
const ownText =
  /^(protocol\/product\/|scripts\/rename-product|scripts\/product-protocol\/names|design\/features\/gateway\/product-(names|rename)\.md$)/

export function openTree(root) {
  const read = (file) => readFileSync(join(root, file), "utf8")
  const outputs = Object.values(productOutputs).filter(
    (file) => !contractPaths.includes(file),
  )
  return {
    read,
    contract: () => readContract(root),
    generated: () => new Map(outputs.map((file) => [file, read(file)])),
    generatorSources: () =>
      [
        generator,
        ...readdirSync(join(root, generatorParts))
          .filter((file) => !/\.test\.mjs$|^names/.test(file))
          .map((file) => join(generatorParts, file)),
      ].map((file) => [file, read(file)]),
    sources: () =>
      git(root, ["ls-files", "-z"])
        .split("\0")
        .filter((file) => isText(file) && !ownText.test(file) && !outputs.includes(file))
        .map((file) => [file, read(file)]),
    permissions() {
      const { manifest } = readContract(root)
      const { policyChecks } = readTable(root)
      return new Set([
        ...Object.values(manifest.methods).map(({ grant }) => grant),
        ...Object.keys(policyChecks),
      ])
    },
  }
}

const needed = [
  "scripts",
  "protocol",
  "crates",
  "packages",
  "src-tauri",
  "package.json",
  "prettier.config.js",
  "rust-toolchain.toml",
  "Cargo.toml",
  "Cargo.lock",
]

export function generatorIn(root) {
  return (contract, generatorFiles) => {
    const copy = mkdtempSync(join(tmpdir(), "rename-product-"))
    try {
      const archive = execFileSync("git", ["archive", "HEAD", ...needed], {
        cwd: root,
        maxBuffer: 1 << 30,
      })
      execFileSync("tar", ["x", "-C", copy], { input: archive })
      symlinkSync(join(root, "node_modules"), join(copy, "node_modules"))
      const contractTexts = contractFiles(contract)
      writeFiles(copy, contractTexts)
      writeFiles(copy, generatorFiles)
      execFileSync("node", [generator], {
        cwd: copy,
        stdio: ["ignore", "ignore", "pipe"],
      })
      execFileSync("npx", ["prettier", "--write", ...contractTexts.keys()], {
        cwd: copy,
        stdio: ["ignore", "ignore", "pipe"],
      })
      const files = new Set([...Object.values(productOutputs), ...contractTexts.keys()])
      return new Map(
        [...files].map((file) => [file, readFileSync(join(copy, file), "utf8")]),
      )
    } finally {
      rmSync(copy, { recursive: true, force: true })
    }
  }
}
