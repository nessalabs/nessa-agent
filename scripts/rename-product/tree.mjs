import { execFileSync } from "node:child_process"
import {
  existsSync,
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
import { errorEnumsByMethod } from "../product-protocol/method-errors.mjs"
import {
  isGeneratedContract,
  productOutputs,
  protocolOutputs,
} from "../product-protocol/outputs.mjs"

const directory = "protocol/product"
const samples = { ConversationView: "samples/conversation-read.json" }
const parts = {
  manifest: "manifest.json",
  schema: "v1.json",
  fixtures: "fixtures.json",
  hints: "surface-hints.json",
  exclusions: "surface-exclusions.json",
  facts: "method-facts.json",
  areas: "areas.json",
}

const contractPaths = [...Object.values(parts), ...Object.values(samples)].map((file) =>
  join(directory, file),
)
const isText = (file) =>
  !/\.(png|jpe?g|gif|ico|icns|svg|woff2?|ttf|otf|gz|zst|zip|tar|enc|m4a|mp[34]|wasm|lock|log|patch|diff|css)$|pnpm-lock/.test(
    file,
  )

const readJson = (root, file) => JSON.parse(readFileSync(join(root, file), "utf8"))

export function readContract(root) {
  const contract = contractFrom((file) => readFileSync(join(root, file), "utf8"))
  const methods = Object.keys(contract.manifest.methods)
  return {
    ...contract,
    errorEnums: errorEnumsByMethod(methods, contract.schema.$defs),
  }
}

export function contractFrom(read) {
  const contract = Object.fromEntries(
    Object.entries(parts).map(([part, file]) => [
      part,
      JSON.parse(read(join(directory, file))),
    ]),
  )
  contract.samples = Object.fromEntries(
    Object.entries(samples).map(([type, file]) => [
      type,
      JSON.parse(read(join(directory, file))),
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

export const stateOf = (root) =>
  git(root, ["rev-parse", "HEAD"]) + git(root, ["status", "--porcelain"])

export function writeResult(root, state, files) {
  const ready = formatted(root, files)
  if (stateOf(root) !== state)
    throw new Error("The files changed while the script ran. Nothing is written.")
  writeFiles(root, ready)
}

export function writeFiles(root, files) {
  for (const [file, text] of files) {
    mkdirSync(dirname(join(root, file)), { recursive: true })
    writeFileSync(join(root, file), text)
  }
}

function inCopy(root, use) {
  const copy = mkdtempSync(join(tmpdir(), "rename-product-"))
  try {
    symlinkSync(join(root, "node_modules"), join(copy, "node_modules"))
    return use(copy)
  } finally {
    rmSync(copy, { recursive: true, force: true })
  }
}

export function formatted(root, files) {
  const pretty = [...files.keys()].filter((file) => /\.(tsx?|mjs|json)$/.test(file))
  const rust = [...files].filter(([file]) => file.endsWith(".rs"))
  return inCopy(root, (copy) => {
    for (const file of ["package.json", "prettier.config.js", ".prettierignore"])
      if (existsSync(join(root, file)))
        writeFileSync(join(copy, file), readFileSync(join(root, file)))
    writeFiles(copy, files)
    for (let at = 0; at < pretty.length; at += 500)
      execFileSync(
        "npx",
        ["prettier", "--write", "--log-level", "warn", ...pretty.slice(at, at + 500)],
        { cwd: copy, stdio: ["ignore", "ignore", "inherit"] },
      )
    const result = new Map(
      [...files.keys()].map((file) => [file, readFileSync(join(copy, file), "utf8")]),
    )
    for (const [file, text] of rust)
      result.set(
        file,
        execFileSync("rustfmt", ["--edition", "2021"], {
          cwd: root,
          input: text,
          encoding: "utf8",
          maxBuffer: 1 << 28,
        }),
      )
    return result
  })
}

const generator = "scripts/generate-product-protocol.mjs"
const generatorParts = "scripts/product-protocol"
const otherProtocol = "protocol/manifest.json"
const otherFiles = new Set([
  otherProtocol,
  ...Object.values(protocolOutputs).map(({ path }) => path),
])
const ownText =
  /^(protocol\/product\/|scripts\/rename-product|scripts\/product-protocol\/names|design\/features\/gateway\/product-(names|rename)\.md$)/

const generatedFiles = (root) => [
  ...new Set([
    ...Object.values(productOutputs),
    ...git(root, ["ls-files", "crates"]).split("\n").filter(isGeneratedContract),
  ]),
]

export function openTree(root) {
  const read = (file) => readFileSync(join(root, file), "utf8")
  const outputs = generatedFiles(root).filter((file) => !contractPaths.includes(file))
  return {
    read,
    contract: () => readContract(root),
    contractIn: (files) => contractFrom((file) => files.get(file)),
    generated: () => new Map(outputs.map((file) => [file, read(file)])),
    generatorSources: () =>
      [
        generator,
        ...readdirSync(join(root, generatorParts))
          .filter((file) => !/\.test\.mjs$|^names/.test(file))
          .map((file) => join(generatorParts, file)),
      ].map((file) => [file, read(file)]),
    sources: () =>
      git(root, ["ls-files", "-s", "-z"])
        .split("\0")
        .filter((line) => line.startsWith("100"))
        .map((line) => line.slice(line.indexOf("\t") + 1))
        .filter(
          (file) =>
            isText(file) &&
            !ownText.test(file) &&
            !outputs.includes(file) &&
            !otherFiles.has(file),
        )
        .map((file) => [file, read(file)])
        .filter(([, text]) => !text.includes("\0")),
    elsewhere() {
      const { manifest } = readContract(root)
      const { policyChecks } = readTable(root)
      return new Set([
        ...Object.values(manifest.methods).map(({ grant }) => grant),
        ...Object.keys(policyChecks),
        ...policyActions(root),
      ])
    },
  }
}

function policyActions(root) {
  return git(root, ["ls-files", "*cedar*schema*"])
    .split("\n")
    .filter(Boolean)
    .flatMap((file) => {
      const text = readFileSync(join(root, file), "utf8")
      if (!file.endsWith(".json"))
        return [...text.matchAll(/"([^"]+)"/g)].map(([, name]) => name)
      return Object.values(JSON.parse(text)).flatMap(({ actions = {} }) =>
        Object.keys(actions),
      )
    })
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
  return (contract, generatorFiles) =>
    inCopy(root, (copy) => {
      const archive = execFileSync("git", ["archive", "HEAD", ...needed], {
        cwd: root,
        maxBuffer: 1 << 30,
      })
      execFileSync("tar", ["x", "-C", copy], { input: archive })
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
      const files = new Set([...generatedFiles(root), ...contractTexts.keys()])
      return new Map(
        [...files].map((file) => [file, readFileSync(join(copy, file), "utf8")]),
      )
    })
}
