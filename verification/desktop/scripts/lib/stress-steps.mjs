import { readdirSync } from "node:fs"

/**
 * The conversation stress steps by kind, one file each under
 * `../stress-steps/`: the file's name is the kind the plan names and its
 * default export runs the step. A new step is a new file, so two pull
 * requests that each add one share no line. Step files import each other
 * directly and never this module.
 */
const directory = new URL("../stress-steps/", import.meta.url)
const files = readdirSync(directory)
  .filter((file) => file.endsWith(".mjs") && !file.endsWith(".test.mjs"))
  .sort()
const modules = await Promise.all(files.map((file) => import(new URL(file, directory))))

/** Each kind's step function. */
export const steps = Object.fromEntries(
  files.map((file, at) => {
    const run = modules[at].default
    if (typeof run !== "function")
      throw new Error(`stress-steps/${file} exports no step function`)
    return [file.slice(0, -".mjs".length), run]
  }),
)

/** Each kind's `plan` export: its number and place in the plan, or undefined. */
export const stepPlans = Object.fromEntries(
  files.map((file, at) => [file.slice(0, -".mjs".length), modules[at].plan]),
)

export const stepPairs = Object.fromEntries(
  files.map((file, at) => [file.slice(0, -".mjs".length), modules[at].pair]),
)
