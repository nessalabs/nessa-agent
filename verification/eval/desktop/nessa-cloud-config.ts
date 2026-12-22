import { writeFileSync } from "node:fs"
import { join } from "node:path"
import shipped from "../../../protocol/defaults/nessa-cloud.json" with { type: "json" }

export function writeCloudConfig(
  directory: string,
  origin: string,
  issuerPublicKey: string,
  pagesUrl = origin,
): string {
  const path = join(directory, "nessa-cloud-eval.json")
  const addresses = Object.fromEntries(Object.keys(shipped).map((name) => [name, origin]))
  writeFileSync(path, JSON.stringify({ ...addresses, pagesUrl, issuerPublicKey }))
  return path
}
