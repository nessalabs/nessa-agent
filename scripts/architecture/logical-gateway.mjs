import { existsSync, readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { vendorPlacementFailures } from "./vendor-placement.mjs"
import { treeChecks } from "./phase-table.mjs"

export const ALLOWLIST_DIR = "docs/design/logical-gateway/allowlist"

export function crateManifests(root) {
  const manifests = new Map()
  const dirs = [
    ...readdirSync(join(root, "crates")).map((name) => `crates/${name}`),
    "src-tauri",
  ]
  for (const dir of dirs) {
    const path = `${dir}/Cargo.toml`
    if (existsSync(join(root, path)))
      manifests.set(path, readFileSync(join(root, path), "utf8"))
  }
  return manifests
}

export function allowlistOf(phase, text) {
  return JSON.parse(text).map((entry) => ({ ...entry, phase }))
}

export function loadAllowlist(root) {
  const dir = join(root, ALLOWLIST_DIR)
  if (!existsSync(dir)) return []
  return readdirSync(dir)
    .filter((name) => name.endsWith(".json"))
    .sort()
    .flatMap((name) =>
      allowlistOf(name.replace(/\.json$/, ""), readFileSync(join(dir, name), "utf8")),
    )
}

export function logicalGatewayFailures(
  root,
  rustSources,
  today = new Date().toISOString().slice(0, 10),
  tests = new Set(),
) {
  return [
    ...vendorPlacementFailures(
      rustSources,
      loadAllowlist(root),
      today,
      crateManifests(root),
      tests,
    ),
    ...treeChecks(root).failures,
  ]
}
