import { readFileSync } from "node:fs"
import { join } from "node:path"
import { namespaceRoot } from "../../../../scripts/dev-agent-config.mjs"

export function leaseTerm(environment) {
  const namespace = namespaceRoot(environment)
  const read = (name) => readFileSync(join(namespace, name), "utf8").trim()
  return {
    epoch: Number(read("deployment.epoch")),
    store: read("deployment.incarnation"),
  }
}
