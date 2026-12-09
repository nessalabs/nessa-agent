import { existsSync, readdirSync } from "node:fs"

const directory = new URL("../stress-fixtures/", import.meta.url)

export async function loadFixtures(from = directory) {
  if (!existsSync(from)) return {}
  const files = readdirSync(from)
    .filter((file) => file.endsWith(".mjs") && !file.endsWith(".test.mjs"))
    .sort()
  const modules = await Promise.all(files.map((file) => import(new URL(file, from))))
  return Object.fromEntries(
    files.map((file, at) => {
      const name = file.slice(0, -".mjs".length)
      const fixture = modules[at].default
      if (fixture?.name !== name)
        throw new Error(`stress-fixtures/${file} names itself ${fixture?.name}`)
      if (!Array.isArray(fixture.needs) || typeof fixture.start !== "function")
        throw new Error(`stress-fixtures/${file} exports no needs list or start function`)
      return [name, fixture]
    }),
  )
}

export const fixtures = await loadFixtures()

export function stepNeeds(module) {
  return [...(module?.plan?.needs ?? []), ...(module?.pair?.needs ?? [])]
}

export function order(names, registry = fixtures) {
  const sorted = []
  const state = new Map()
  const visit = (name, path) => {
    if (!Object.hasOwn(registry, name))
      throw new Error(
        `unknown stress fixture ${name}${path.length ? ` (needed by ${path.at(-1)})` : ""}`,
      )
    if (state.get(name) === "done") return
    if (state.get(name) === "visiting")
      throw new Error(
        `stress fixtures need each other in a cycle: ${[...path.slice(path.indexOf(name)), name].join(" -> ")}`,
      )
    state.set(name, "visiting")
    for (const need of registry[name].needs) visit(need, [...path, name])
    state.set(name, "done")
    sorted.push(name)
  }
  for (const name of [...names].sort()) visit(name, [])
  return sorted
}

export function neededBy(stepModules, registry = fixtures) {
  return order(new Set(stepModules.flatMap(stepNeeds)), registry)
}

export async function startFixtures(names, context, registry = fixtures) {
  const started = []
  const handles = {}
  const environment = {}
  const setBy = {}
  const close = async () => {
    const failures = []
    while (started.length) {
      const { name, handle } = started.pop()
      try {
        await handle.close?.()
      } catch (error) {
        failures.push(
          new Error(`closing stress fixture ${name}: ${error?.message ?? error}`, {
            cause: error,
          }),
        )
      }
    }
    if (failures.length)
      throw new AggregateError(failures, "stress fixture cleanup failed")
  }
  try {
    for (const name of order(names, registry)) {
      const deferred = []
      const closeOwn = async (handle) => {
        const failures = []
        for (const step of [
          ...(handle?.close ? [() => handle.close()] : []),
          ...deferred.reverse(),
        ])
          await Promise.resolve()
            .then(step)
            .catch((error) => failures.push(error))
        if (failures.length) throw new AggregateError(failures, `${name} cleanup failed`)
      }
      let handle
      try {
        handle = await registry[name].start({
          ...context,
          fixtures: { ...handles },
          environment: { ...environment },
          defer: (step) => deferred.push(step),
        })
      } catch (error) {
        await closeOwn(null).catch((cleanup) => {
          error.cleanup = cleanup
        })
        throw error
      }
      started.push({ name, handle: { close: () => closeOwn(handle) } })
      handles[name] = handle
      for (const [key, value] of Object.entries(handle.environment ?? {})) {
        if (Object.hasOwn(setBy, key))
          throw new Error(`stress fixtures ${setBy[key]} and ${name} both set ${key}`)
        setBy[key] = name
        environment[key] = value
      }
    }
  } catch (error) {
    await close().catch((cleanup) => {
      error.cleanup = cleanup
    })
    throw error
  }
  return { handles, environment, close }
}
