import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { pathToFileURL } from "node:url"
import { option } from "./cli.mjs"

export function jsonVersion(text) {
  const version = JSON.parse(text).version
  return typeof version === "string" ? version : undefined
}

export function cargoVersion(text) {
  let inPackage = false
  for (const line of text.split(/\r?\n/)) {
    const trimmed = line.trim()
    if (trimmed.startsWith("[")) {
      inPackage = trimmed === "[package]"
      continue
    }
    if (!inPackage) continue
    const declared = trimmed.match(/^version\s*=\s*"([^"]*)"\s*(?:#.*)?$/)
    if (declared) return declared[1]
  }
  return undefined
}

export function taggedVersion(tag) {
  const named = tag?.trim().replace(/^refs\/tags\//, "")
  const matched = named?.match(/^v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$/)
  return matched ? matched[1] : undefined
}

export function isPrerelease(version) {
  return /-/.test(version ?? "")
}

export function versionAgreement({ tag, sources }) {
  const tagged = taggedVersion(tag)
  if (!tagged)
    return {
      kind: "Unnamed",
      tag,
      reason:
        `${tag ?? "(no tag)"} is not a release tag. A release tag is v followed by a ` +
        `semantic version, such as v0.1.0.`,
    }
  const disagreeing = sources.filter((source) => source.version !== tagged)
  if (disagreeing.length > 0) return { kind: "Disagreed", tagged, sources, disagreeing }
  return { kind: "Agreed", version: tagged }
}

export function agreementReport(agreement) {
  if (agreement.kind === "Unnamed") return agreement.reason
  const said = (source) =>
    `  ${source.name}: ${source.version ?? "(no version declared)"}`
  return [
    `The tag ${agreement.tagged} does not agree with the version this build would carry.`,
    ...agreement.sources.map(said),
    ``,
    `The updater matches on the version in src-tauri/tauri.conf.json, so a release`,
    `published under a different number describes a bundle that reports another one:`,
    `installed apps then see no update, or the same update forever, with no error.`,
    ``,
    `Set every file above to ${agreement.tagged}, or tag the version they already`,
    `declare. Nothing was built and nothing was published.`,
  ].join("\n")
}

export function declaredVersions(root, read = readFileSync) {
  return [
    {
      name: "package.json",
      version: jsonVersion(read(resolve(root, "package.json"), "utf8")),
    },
    {
      name: "src-tauri/Cargo.toml",
      version: cargoVersion(read(resolve(root, "src-tauri/Cargo.toml"), "utf8")),
    },
    {
      name: "src-tauri/tauri.conf.json",
      version: jsonVersion(read(resolve(root, "src-tauri/tauri.conf.json"), "utf8")),
    },
  ]
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main()

function main() {
  const root = resolve(import.meta.dirname, "../..")
  const tag = option(process.argv.slice(2), "tag", process.env.GITHUB_REF_NAME)
  const agreement = versionAgreement({ tag, sources: declaredVersions(root) })
  if (agreement.kind !== "Agreed") {
    console.error(agreementReport(agreement))
    process.exit(1)
  }
  const wanted = option(process.argv.slice(2), "print", "version")
  if (wanted === "version") process.stdout.write(`${agreement.version}\n`)
  else if (wanted === "prerelease")
    process.stdout.write(`${isPrerelease(agreement.version)}\n`)
  else {
    console.error(`--print takes "version" or "prerelease", not ${wanted}`)
    process.exit(1)
  }
}
