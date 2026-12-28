export const TEST_FEATURES = ["contract-tests", "test-support"]

const isTest = (feature) => TEST_FEATURES.includes(feature)

function turnsOn(features, name, dependency, seen = new Set()) {
  if (seen.has(name)) return false
  seen.add(name)
  return (features[name] ?? []).some(
    (item) =>
      item === `dep:${dependency}` ||
      item.startsWith(`${dependency}/`) ||
      turnsOn(features, item, dependency, seen),
  )
}

export function isForTests(pkg, dep) {
  if (dep.kind === "dev") return true
  if (!dep.optional) return false
  const features = pkg.features ?? {}
  const users = Object.keys(features).filter((name) =>
    turnsOn(features, name, dep.rename ?? dep.name),
  )
  return users.length > 0 && users.every(isTest)
}

export function featuresLent(pkg, dep) {
  const name = dep.rename ?? dep.name
  return Object.entries(pkg.features ?? {})
    .filter(([feature]) => !isTest(feature))
    .flatMap(([, items]) => items)
    .map((item) => item.split("/"))
    .filter(([lent, part]) => part && lent.replace("?", "") === name)
    .map(([, part]) => part)
}

export function testFeatureFailures(packages) {
  const failures = []
  for (const pkg of packages) {
    for (const dep of pkg.dependencies ?? []) {
      if (isForTests(pkg, dep)) continue
      for (const feature of (dep.features ?? []).filter(isTest))
        failures.push(
          `${pkg.manifest}: asks ${dep.name} for ${feature} outside [dev-dependencies], so a program would be built with test code. Move it there`,
        )
    }
    for (const [name, items] of Object.entries(pkg.features ?? {})) {
      if (isTest(name)) continue
      for (const item of items.filter((entry) => isTest(entry.split("/").at(-1))))
        failures.push(
          `${pkg.manifest}: feature ${name} turns on ${item}. Only ${TEST_FEATURES.join(" and ")} may`,
        )
    }
  }
  return failures
}
