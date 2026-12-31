export const count = (lines) => lines.toLocaleString("en-US")

export function countLines(text) {
  return text.split("\n").length - (text === "" || text.endsWith("\n") ? 1 : 0)
}

export const isPlainObject = (value) => {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false
  const proto = Object.getPrototypeOf(value)
  return proto === Object.prototype || proto === null
}

export const isPositiveLimit = (value) =>
  typeof value === "number" && Number.isSafeInteger(value) && value > 0

export const isNonNegativeSize = (value) =>
  typeof value === "number" && Number.isSafeInteger(value) && value >= 0

export function parseSizeBudgets(rawText, { label, keyDescription, allowEmpty = false }) {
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
        `${label}: must be a JSON object mapping ${keyDescription} to positive whole-number line limits`,
      ],
    }
  }
  const keys = Object.keys(parsed)
  if (!allowEmpty && keys.length === 0) {
    return {
      budgets: null,
      failures: [`${label}: it has no limits, so nothing is checked`],
    }
  }
  const failures = []
  for (const name of keys) {
    const limit = Object.hasOwn(parsed, name) ? parsed[name] : undefined
    if (!isPositiveLimit(limit)) {
      failures.push(`${label}: "${name}" must have a positive whole-number line limit`)
    }
  }
  return failures.length > 0
    ? { budgets: null, failures }
    : { budgets: parsed, failures: [] }
}

export function crateRenamesFromLayers(crates, currentCrates, baseCrates) {
  if (
    !isPlainObject(crates) ||
    !(currentCrates instanceof Set) ||
    !(baseCrates instanceof Set)
  ) {
    return new Map()
  }
  const claimed = new Map()
  const duplicated = new Set()
  for (const [name, entry] of Object.entries(crates)) {
    if (!isPlainObject(entry) || !Object.hasOwn(entry, "movedFrom")) continue
    const oldName = entry.movedFrom
    if (typeof oldName !== "string" || oldName === "" || oldName === name) continue
    if (!currentCrates.has(name) || currentCrates.has(oldName)) continue
    if (!baseCrates.has(oldName) || baseCrates.has(name)) continue
    if (claimed.has(oldName)) duplicated.add(oldName)
    else claimed.set(oldName, name)
  }
  const renames = new Map()
  for (const [oldName, newName] of claimed) {
    if (!duplicated.has(oldName)) renames.set(newName, oldName)
  }
  return renames
}

export function baseMonotonicityFailures(
  sizes,
  budgets,
  base,
  { budgetPath, defaultLimit, subject, renames = null },
) {
  if (base === null || base === undefined) return []
  if (base.missing) {
    return [
      `${budgetPath}: ${base.ref} is not fetched, so ${subject} size limits cannot be compared with it; fetch the base branch before this check`,
    ]
  }
  const failures = []
  if (!isPlainObject(base.table)) {
    return [
      `${budgetPath}: base table at ${base.ref} is not a valid object; cannot verify limits did not rise`,
    ]
  }
  for (const name of Object.keys(base.table)) {
    const previous = Object.hasOwn(base.table, name) ? base.table[name] : undefined
    if (!isPositiveLimit(previous)) {
      failures.push(
        `${budgetPath}: base limit for "${name}" at ${base.ref} is not a positive whole number; cannot verify limits did not rise`,
      )
    }
  }
  if (failures.length > 0) return failures

  const reverseRenames = new Map()
  if (renames instanceof Map) {
    const duplicatedTargets = new Set()
    for (const [newKey, oldKey] of renames) {
      if (typeof oldKey !== "string" || oldKey === "" || oldKey === newKey) continue
      if (reverseRenames.has(oldKey)) duplicatedTargets.add(oldKey)
      else reverseRenames.set(oldKey, newKey)
    }
    for (const oldKey of duplicatedTargets) reverseRenames.delete(oldKey)
  }

  const consumedRenames = new Set()
  for (const name of Object.keys(budgets)) {
    const limit = Object.hasOwn(budgets, name) ? budgets[name] : undefined
    if (!isPositiveLimit(limit)) continue
    let previousKey = null
    if (Object.hasOwn(base.table, name)) {
      previousKey = name
    } else if (renames instanceof Map && renames.has(name)) {
      const candidate = renames.get(name)
      if (
        typeof candidate === "string" &&
        Object.hasOwn(base.table, candidate) &&
        !Object.hasOwn(budgets, candidate) &&
        !consumedRenames.has(candidate)
      ) {
        previousKey = candidate
        consumedRenames.add(candidate)
      }
    }
    if (previousKey !== null) {
      const previous = base.table[previousKey]
      if (limit > previous) {
        failures.push(
          `${budgetPath}: ${name} limit rose from ${count(previous)} to ${count(limit)} against ${base.ref}; limits may only fall. Split code out instead of raising the limit`,
        )
      }
    } else if (limit > defaultLimit) {
      failures.push(
        `${budgetPath}: ${name} was added with limit ${count(limit)} against ${base.ref}, above ${count(defaultLimit)}; new limits over ${count(defaultLimit)} are not allowed. Split code out instead of raising the limit`,
      )
    }
  }

  for (const name of Object.keys(base.table)) {
    const currentName =
      !sizes.has(name) && reverseRenames.has(name) ? reverseRenames.get(name) : name
    if (
      Object.hasOwn(budgets, name) ||
      Object.hasOwn(budgets, currentName) ||
      !sizes.has(currentName)
    ) {
      continue
    }
    const previous = Object.hasOwn(base.table, name) ? base.table[name] : undefined
    const actual = sizes.get(currentName)
    const graduated =
      previous > defaultLimit && isNonNegativeSize(actual) && actual <= defaultLimit
    if (!graduated) {
      failures.push(
        `${budgetPath}: ${currentName} (limit ${count(previous)} at ${base.ref}) cannot be removed from ${budgetPath} while still in the workspace unless it was grandfathered above ${count(defaultLimit)} and is now at or under ${count(defaultLimit)}. Split code out instead of raising or removing the limit`,
      )
    }
  }

  return failures
}
