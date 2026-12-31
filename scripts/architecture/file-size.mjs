import { isGeneratedContract } from "../product-protocol/outputs.mjs"
import {
  baseMonotonicityFailures,
  count,
  countLines,
  isNonNegativeSize,
  isPlainObject,
  isPositiveLimit,
  parseSizeBudgets,
} from "./size-budget.mjs"

export { countLines }

export const FILE_SIZE_BUDGETS = "scripts/architecture/file-size-budgets.json"

export const FILE_SIZE_LIMIT = 800

const EXCLUDED_DIRS = new Set(["tests", "benches", "examples"])

export function isCheckedRustFile(path) {
  if (typeof path !== "string") return false
  const normalized = path.replaceAll("\\", "/")
  if (!normalized.startsWith("crates/") || !normalized.endsWith(".rs")) return false
  if (isGeneratedContract(normalized)) return false
  const parts = normalized.split("/")
  for (let index = 0; index < parts.length - 1; index += 1) {
    if (EXCLUDED_DIRS.has(parts[index])) return false
  }
  const fileName = parts[parts.length - 1]
  if (
    fileName === "tests.rs" ||
    fileName.endsWith("_tests.rs") ||
    fileName.endsWith("_proofs.rs")
  ) {
    return false
  }
  return true
}

export function rustFileSizes(sources) {
  const sizes = new Map()
  for (const [rawPath, text] of sources) {
    const normalized = rawPath.replaceAll("\\", "/")
    if (!isCheckedRustFile(normalized)) continue
    if (typeof text !== "string") {
      sizes.set(normalized, Number.NaN)
      continue
    }
    sizes.set(normalized, countLines(text))
  }
  return sizes
}

export function parseFileSizeBudgets(rawText, label = FILE_SIZE_BUDGETS) {
  return parseSizeBudgets(rawText, {
    label,
    keyDescription: "Rust file paths",
    allowEmpty: true,
  })
}

function fileRenamesFromCrates(sizes, budgets, crateRenames) {
  if (!(crateRenames instanceof Map) || crateRenames.size === 0) return null
  const renames = new Map()
  for (const path of new Set([...sizes.keys(), ...Object.keys(budgets)])) {
    if (!path.startsWith("crates/")) continue
    const rest = path.slice("crates/".length)
    const slash = rest.indexOf("/")
    if (slash <= 0) continue
    const crateName = rest.slice(0, slash)
    if (!crateRenames.has(crateName)) continue
    renames.set(path, `crates/${crateRenames.get(crateName)}${rest.slice(slash)}`)
  }
  return renames
}

export function fileSizeFailures(sizes, budgets, base = null, crateRenames = null) {
  if (!isPlainObject(budgets)) {
    return [
      `${FILE_SIZE_BUDGETS}: must be a JSON object mapping Rust file paths to positive whole-number line limits`,
    ]
  }
  if (!(sizes instanceof Map) || sizes.size === 0) {
    return [`${FILE_SIZE_BUDGETS}: no checked Rust files were measured`]
  }

  const failures = []
  for (const path of Object.keys(budgets)) {
    const limit = Object.hasOwn(budgets, path) ? budgets[path] : undefined
    if (!isPositiveLimit(limit)) {
      failures.push(
        `${FILE_SIZE_BUDGETS}: "${path}" must have a positive whole-number line limit`,
      )
      continue
    }
    if (!sizes.has(path)) {
      failures.push(
        `${FILE_SIZE_BUDGETS}: ${path} is not a checked Rust file under crates/; take it off`,
      )
    }
  }

  for (const [path, actual] of sizes) {
    if (!isNonNegativeSize(actual)) {
      failures.push(`${path}: measured line count is not a non-negative whole number`)
      continue
    }
    if (Object.hasOwn(budgets, path)) {
      const limit = budgets[path]
      if (!isPositiveLimit(limit)) continue
      if (actual > limit) {
        failures.push(
          `${path}: has ${count(actual)} lines, over its limit of ${count(limit)} in ${FILE_SIZE_BUDGETS}. Split code out into smaller modules instead of raising the limit`,
        )
      }
    } else if (actual > FILE_SIZE_LIMIT) {
      failures.push(
        `${path}: has ${count(actual)} lines, over the ${count(FILE_SIZE_LIMIT)}-line limit. Split code out into smaller modules instead of adding a limit in ${FILE_SIZE_BUDGETS}`,
      )
    }
  }

  failures.push(
    ...baseMonotonicityFailures(sizes, budgets, base, {
      budgetPath: FILE_SIZE_BUDGETS,
      defaultLimit: FILE_SIZE_LIMIT,
      subject: "file",
      renames: fileRenamesFromCrates(sizes, budgets, crateRenames),
    }),
  )
  return failures
}
