import { readdirSync } from "node:fs"
import { random } from "./seeded-random.mjs"

export const KNOBS = {
  seed: { default: 1 },
  waves: { default: 0 },
}

const directory = new URL("../chaos-actions/", import.meta.url)

export async function loadActions(from = directory) {
  const files = readdirSync(from)
    .filter((file) => file.endsWith(".mjs") && !file.endsWith(".test.mjs"))
    .sort()
  const modules = await Promise.all(files.map((file) => import(new URL(file, from))))
  return Object.fromEntries(
    files.map((file, at) => {
      const kind = file.slice(0, -".mjs".length)
      const action = modules[at].default
      if (action?.kind !== kind)
        throw new Error(`chaos-actions/${file} names itself ${action?.kind}`)
      if (!Array.isArray(action.needs) || typeof action.apply !== "function")
        throw new Error(`chaos-actions/${file} exports no needs list or apply function`)
      if (!Number.isInteger(action.weight) || action.weight < 1)
        throw new Error(`chaos-actions/${file} has no whole weight of 1 or more`)
      return [kind, action]
    }),
  )
}

export function knobsFrom(options = {}, env = process.env) {
  const knobs = {}
  for (const [name, knob] of Object.entries(KNOBS)) {
    const raw = options[name] ?? env[`NESSA_ENTERPRISE_CHAOS_${name.toUpperCase()}`]
    const value = raw === undefined || raw === "" ? knob.default : Number(raw)
    if (!Number.isSafeInteger(value) || value < 0)
      throw new Error(`${name} is a whole number, 0 or more: ${JSON.stringify(raw)}`)
    knobs[name] = value
  }
  return knobs
}

export function chosenActions(actions, only) {
  if (!only) return actions
  const names = only
    .split(",")
    .map((name) => name.trim())
    .filter(Boolean)
  const unknown = names.filter((name) => !Object.hasOwn(actions, name))
  if (unknown.length) throw new Error(`no chaos action ${unknown.join(", ")}`)
  return Object.fromEntries(names.map((name) => [name, actions[name]]))
}

export function planWaves({ seed, waves }, actions) {
  const kinds = Object.keys(actions).sort()
  if (waves === 0 || kinds.length === 0) return []
  const total = kinds.reduce((sum, kind) => sum + actions[kind].weight, 0)
  const next = random(seed)
  return Array.from({ length: waves }, (_, wave) => {
    let pick = next() * total
    const kind = kinds.find((each) => (pick -= actions[each].weight) < 0) ?? kinds.at(-1)
    return { wave, kind }
  })
}
