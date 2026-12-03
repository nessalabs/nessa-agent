import { existsSync, readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { ALLOWLIST, vendorPlacementFailures } from "./vendor-placement.mjs"
import { treeChecks } from "./phase-table.mjs"

function crateManifests(root) {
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

export function logicalGatewayFailures(
  root,
  rustSources,
  today = new Date().toISOString().slice(0, 10),
) {
  return [
    ...vendorPlacementFailures(rustSources, ALLOWLIST, today, crateManifests(root)),
    ...treeChecks(root).failures,
  ]
}
