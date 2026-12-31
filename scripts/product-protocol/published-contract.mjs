import { readFileSync } from "node:fs"

import { productAreas, SHARED } from "./areas.mjs"
import { clientAreaSource, contractSource } from "./outputs.mjs"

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

export function publishedTsMethodMap() {
  return productAreas
    .map((area) =>
      readFileSync(
        new URL(`../../${clientAreaSource(area)}/methods.ts`, import.meta.url),
        "utf8",
      ),
    )
    .join("\n")
}

export async function publishedTsMethodRules() {
  const shared = await import(
    new URL(`../../${clientAreaSource(SHARED)}/method-rules.ts`, import.meta.url)
  )
  const productMethodRules = {}
  for (const area of productAreas) {
    const { areaMethodRules } = await import(
      new URL(`../../${clientAreaSource(area)}/method-rules.ts`, import.meta.url)
    )
    Object.assign(productMethodRules, areaMethodRules)
  }
  return { productTimeLimits: shared.productTimeLimits, productMethodRules }
}

export async function publishedTsMethodErrors() {
  const productMethodErrors = {}
  for (const area of productAreas) {
    const { areaMethodErrors } = await import(
      new URL(`../../${clientAreaSource(area)}/shapes.ts`, import.meta.url)
    )
    Object.assign(productMethodErrors, areaMethodErrors)
  }
  return productMethodErrors
}

export async function publishedTsSharedTypes() {
  return import(new URL(`../../${clientAreaSource(SHARED)}/types.ts`, import.meta.url))
}
