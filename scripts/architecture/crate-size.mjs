import {
  baseMonotonicityFailures,
  count,
  isNonNegativeSize,
  isPlainObject,
  isPositiveLimit,
  parseSizeBudgets,
} from "./size-budget.mjs"

export const CRATE_SIZE_BUDGETS = "scripts/architecture/crate-size-budgets.json"

export const CRATE_SIZE_LIMIT = 20_000

export function parseCrateSizeBudgets(rawText, label = CRATE_SIZE_BUDGETS) {
  return parseSizeBudgets(rawText, {
    label,
    keyDescription: "crate names",
    allowEmpty: false,
  })
}

export function crateSizeFailures(
  sizes,
  budgets,
  manifests = new Map(),
  base = null,
  renames = null,
) {
  if (!isPlainObject(budgets)) {
    return [
      `${CRATE_SIZE_BUDGETS}: must be a JSON object mapping crate names to positive whole-number line limits`,
    ]
  }
  const budgetKeys = Object.keys(budgets)
  if (budgetKeys.length === 0) {
    return [`${CRATE_SIZE_BUDGETS}: it has no limits, so nothing is checked`]
  }

  const failures = []
  for (const [name, manifest] of manifests) {
    if (!sizes.has(name)) {
      failures.push(`${manifest}: missing measured line count for ${name}`)
    }
  }

  for (const name of budgetKeys) {
    const limit = Object.hasOwn(budgets, name) ? budgets[name] : undefined
    if (!isPositiveLimit(limit)) {
      failures.push(
        `${CRATE_SIZE_BUDGETS}: "${name}" must have a positive whole-number line limit`,
      )
      continue
    }
    if (!sizes.has(name)) {
      failures.push(
        `${CRATE_SIZE_BUDGETS}: ${name} is not a crate of the workspace; take it off`,
      )
    }
  }

  for (const [name, actual] of sizes) {
    const where = manifests.get(name) ?? name
    if (!isNonNegativeSize(actual)) {
      failures.push(
        `${where}: measured line count for ${name} is not a non-negative whole number`,
      )
      continue
    }
    if (Object.hasOwn(budgets, name)) {
      const limit = budgets[name]
      if (!isPositiveLimit(limit)) continue
      if (actual > limit) {
        failures.push(
          `${where}: ${name} has ${count(actual)} lines under src, over its limit of ${count(limit)} in ${CRATE_SIZE_BUDGETS}. Split code out into a smaller crate instead of raising the limit`,
        )
      }
    } else if (actual > CRATE_SIZE_LIMIT) {
      failures.push(
        `${where}: ${name} has ${count(actual)} lines under src, over the ${count(CRATE_SIZE_LIMIT)}-line limit. Split code out into a smaller crate instead of adding a limit in ${CRATE_SIZE_BUDGETS}`,
      )
    }
  }

  failures.push(
    ...baseMonotonicityFailures(sizes, budgets, base, {
      budgetPath: CRATE_SIZE_BUDGETS,
      defaultLimit: CRATE_SIZE_LIMIT,
      subject: "crate",
      renames,
    }),
  )
  return failures
}
