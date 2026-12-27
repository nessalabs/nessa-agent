export const CRATE_SIZE_BUDGETS = "scripts/architecture/crate-size-budgets.json"

export const CRATE_SIZE_LIMIT = 20_000

const count = (lines) => lines.toLocaleString("en-US")

const isPlainObject = (value) => {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false
  const proto = Object.getPrototypeOf(value)
  return proto === Object.prototype || proto === null
}

const isPositiveLimit = (value) =>
  typeof value === "number" && Number.isSafeInteger(value) && value > 0

const isNonNegativeSize = (value) =>
  typeof value === "number" && Number.isSafeInteger(value) && value >= 0

export function parseCrateSizeBudgets(rawText, label = CRATE_SIZE_BUDGETS) {
  if (typeof rawText !== "string") {
    return {
      budgets: null,
      failures: [
        `${label}: missing or unreadable; expected a JSON object of line limits`,
      ],
    }
  }
  let parsed
  try {
    parsed = JSON.parse(rawText)
  } catch (error) {
    const detail = error instanceof Error ? error.message : String(error)
    return {
      budgets: null,
      failures: [`${label}: could not parse JSON (${detail})`],
    }
  }
  if (!isPlainObject(parsed)) {
    return {
      budgets: null,
      failures: [
        `${label}: must be a JSON object mapping crate names to positive whole-number line limits`,
      ],
    }
  }
  const keys = Object.keys(parsed)
  if (keys.length === 0) {
    return {
      budgets: null,
      failures: [`${label}: it has no limits, so nothing is checked`],
    }
  }
  const failures = []
  for (const name of keys) {
    if (!isPositiveLimit(parsed[name])) {
      failures.push(`${label}: "${name}" must have a positive whole-number line limit`)
    }
  }
  return failures.length > 0
    ? { budgets: null, failures }
    : { budgets: parsed, failures: [] }
}

function baseMonotonicityFailures(sizes, budgets, base) {
  if (base === null || base === undefined) return []
  if (base.missing) {
    return [
      `${CRATE_SIZE_BUDGETS}: ${base.ref} is not fetched, so crate size limits cannot be compared with it; fetch the base branch before this check`,
    ]
  }
  const failures = []
  if (!isPlainObject(base.table)) {
    return [
      `${CRATE_SIZE_BUDGETS}: base table at ${base.ref} is not a valid object; cannot verify limits did not rise`,
    ]
  }
  for (const name of Object.keys(base.table)) {
    if (!isPositiveLimit(base.table[name])) {
      failures.push(
        `${CRATE_SIZE_BUDGETS}: base limit for "${name}" at ${base.ref} is not a positive whole number; cannot verify limits did not rise`,
      )
    }
  }
  if (failures.length > 0) return failures

  for (const name of Object.keys(budgets)) {
    const limit = budgets[name]
    if (!isPositiveLimit(limit)) continue
    if (Object.hasOwn(base.table, name)) {
      const previous = base.table[name]
      if (limit > previous) {
        failures.push(
          `${CRATE_SIZE_BUDGETS}: ${name} limit rose from ${count(previous)} to ${count(limit)} against ${base.ref}; limits may only fall. Split code out instead of raising the limit`,
        )
      }
    } else if (limit > CRATE_SIZE_LIMIT) {
      failures.push(
        `${CRATE_SIZE_BUDGETS}: ${name} was added with limit ${count(limit)} against ${base.ref}, above ${count(CRATE_SIZE_LIMIT)}; new limits over ${count(CRATE_SIZE_LIMIT)} are not allowed. Split code out instead of raising the limit`,
      )
    }
  }

  for (const name of Object.keys(base.table)) {
    if (Object.hasOwn(budgets, name) || !sizes.has(name)) continue
    const previous = base.table[name]
    const actual = sizes.get(name)
    const graduated =
      previous > CRATE_SIZE_LIMIT &&
      isNonNegativeSize(actual) &&
      actual <= CRATE_SIZE_LIMIT
    if (!graduated) {
      failures.push(
        `${CRATE_SIZE_BUDGETS}: ${name} (limit ${count(previous)} at ${base.ref}) cannot be removed from ${CRATE_SIZE_BUDGETS} while still in the workspace unless it was grandfathered above ${count(CRATE_SIZE_LIMIT)} and is now at or under ${count(CRATE_SIZE_LIMIT)}. Split code out instead of raising or removing the limit`,
      )
    }
  }

  return failures
}

export function crateSizeFailures(sizes, budgets, manifests = new Map(), base = null) {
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
    const limit = budgets[name]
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

  failures.push(...baseMonotonicityFailures(sizes, budgets, base))
  return failures
}
