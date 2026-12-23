import { readFileSync } from "node:fs"

import { productAreas } from "./areas.mjs"
import { contractSource } from "./outputs.mjs"

export function publishedMethodTypes() {
  return productAreas
    .map((area) => {
      const path = new URL(`../../${contractSource(area)}/methods.rs`, import.meta.url)
      const rust = readFileSync(path, "utf8")
      const wire = Object.fromEntries(
        [...rust.matchAll(/pub const (\w+): &str =\s*("[^"]+");/g)].map((found) =>
          found.slice(1),
        ),
      )
      return rust.replace(/names::(\w+);/g, (_, name) => `${wire[name]};`)
    })
    .join("\n")
}
