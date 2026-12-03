import { ALLOWLIST, vendorPlacementFailures } from "./vendor-placement.mjs"
import { treeChecks } from "./phase-table.mjs"

export function logicalGatewayFailures(
  root,
  rustSources,
  today = new Date().toISOString().slice(0, 10),
) {
  return [
    ...vendorPlacementFailures(rustSources, ALLOWLIST, today),
    ...treeChecks(root).failures,
  ]
}
