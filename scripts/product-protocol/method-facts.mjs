import { flatShape } from "./error-details.mjs"
import { answeredWithin } from "./time-limits.mjs"

const promises = ["safe", "remembered", "once"]
const fields = [
  "changes",
  "repeat",
  "guard",
  "ends",
  "proofs",
  "requestIdOf",
  "errors",
  "anyErrorDetails",
  "answeredWithin",
]
const endingVerb = /^(delete|remove|revoke|cancel|close|end|deny)([A-Z]|$)/

export function methodFacts({
  facts,
  methods,
  defs,
  hints,
  names,
  sharedErrors,
  errorEnums,
  errorGroups = {},
  timeLimits,
}) {
  const taken = new Set()
  const inFull = (errors, refuse) =>
    errors.flatMap((entry) => {
      if (typeof entry === "string") return [entry]
      const { group, ...rest } = entry ?? {}
      if (!Object.hasOwn(errorGroups, group) || Object.keys(rest).length > 0)
        refuse(`${JSON.stringify(entry)} is neither a code nor one of the errorGroups`)
      taken.add(group)
      return errorGroups[group]
    })
  const shared = new Set(sharedErrors.map(({ code }) => code))
  for (const method of Object.keys(facts))
    if (!Object.hasOwn(methods, method))
      throw new Error(`Method facts name ${method}, which is not a manifest method`)
  const all = Object.fromEntries(
    Object.keys(methods).map((method) => {
      if (!Object.hasOwn(facts, method))
        throw new Error(
          `Method ${method} has no row in protocol/product/method-facts.json: say whether it changes something and what a repeat does`,
        )
      const fact = facts[method]
      const refuse = (reason) => {
        throw new Error(`Method facts of ${method}: ${reason}`)
      }
      for (const key of Object.keys(fact))
        if (!fields.includes(key)) refuse(`unknown field ${key}`)
      const { changes, repeat, guard, ends, proofs, requestIdOf } = fact
      if (typeof changes !== "boolean") refuse("changes must be true or false")
      if (!promises.includes(repeat))
        refuse(`repeat must be one of ${promises.join(", ")}`)
      if (changes && Object.hasOwn(hints, method) && hints[method].readOnly)
        refuse("the surface hints call it read-only")
      const own = {}
      if (fact.errors !== undefined) {
        if (!Array.isArray(fact.errors)) refuse("errors must be a list without doubles")
        const errors = inFull(fact.errors, refuse)
        if (new Set(errors).size !== errors.length)
          refuse("errors must be a list without doubles")
        const enums = errorEnums[method] ?? []
        const known = enums.flatMap((name) => defs[name].enum)
        for (const code of errors) {
          if (shared.has(code)) refuse(`${code} is a refusal any method may give`)
          if (!known.includes(code))
            refuse(
              `${code} is not a code of ${enums.join(" or ") || "any enum of the schema"}`,
            )
        }
        own.errors = errors
      }
      const { anyErrorDetails } = fact
      if (anyErrorDetails !== undefined) {
        if (own.errors === undefined) refuse("anyErrorDetails go beside listed errors")
        own.anyErrorDetails = flatShape(anyErrorDetails, defs, refuse)
      }
      const params = methods[method].params
      const takes = params === null ? {} : (defs[params].properties ?? {})
      const required = params === null ? [] : (defs[params].required ?? [])
      const within = answeredWithin(fact.answeredWithin, {
        ...timeLimits,
        takes,
        required,
        lane: methods[method].lane,
        refuse,
      })
      if (within !== undefined) own.answeredWithin = within
      const reasons = [guard, ends, proofs].filter((reason) => reason !== undefined)
      const takesId = Object.hasOwn(takes, "requestId")
      if (requestIdOf !== undefined) {
        if (typeof requestIdOf !== "string" || requestIdOf.trim() === "")
          refuse("requestIdOf says what its requestId names")
        if (!changes || !takesId) refuse("requestIdOf is for a change with a requestId")
        if (repeat === "remembered")
          refuse("remembered needs a requestId of its own call")
      } else if (changes && takesId && takes.requestId.pattern !== undefined)
        refuse("its requestId has a fixed form, so say with requestIdOf what it names")
      if (!changes) {
        if (repeat !== "safe" || reasons.length)
          refuse("a method that changes nothing is safe to repeat, for no other reason")
        return [method, { changes, repeat, requestId: false, ...own }]
      }
      if (repeat === "once" && reasons.length) refuse("once needs no reason")
      if (repeat === "safe") {
        if (reasons.length !== 1 || proofs !== undefined)
          refuse("a change is safe to repeat for its guard or for what it ends")
        if (!required.includes(guard ?? ends))
          refuse(`${guard ?? ends} is not a required param`)
        if (
          guard !== undefined &&
          (names.fields[params]?.[guard] ?? guard) !== "ifRevision"
        )
          refuse(`${guard} is not a revision guard in names.json`)
        if (guard !== undefined && takes[guard].type !== "integer")
          refuse(`${guard} is not a number that only grows, so it can come back`)
        const name = names.methods[method]?.name ?? method
        if (ends !== undefined && !endingVerb.test(name.split(".").at(-1)))
          refuse(`${name} does not end anything`)
      }
      if (repeat === "remembered") {
        if (
          reasons.length !== 1 ||
          !Array.isArray(proofs) ||
          proofs.length === 0 ||
          !proofs.every((proof) => /^crates\/.+\.rs::\w+$/.test(proof))
        )
          refuse("remembered names the tests that prove it, as path::test")
        if (!required.includes("requestId")) refuse("remembered needs a requestId")
      }
      return [
        method,
        { changes, repeat, requestId: takesId && requestIdOf === undefined, ...own },
      ]
    }),
  )
  for (const group of Object.keys(errorGroups))
    if (!taken.has(group)) throw new Error(`No method lists the error group ${group}`)
  return all
}

export function neverGivenCodes(facts, defs, errorEnums, sharedErrors) {
  const shared = new Set(sharedErrors.map(({ code }) => code))
  return [...new Set(Object.values(errorEnums).flat())].flatMap((name) => {
    const methods = Object.keys(facts).filter((method) =>
      errorEnums[method].includes(name),
    )
    if (methods.some((method) => facts[method].errors === undefined)) return []
    const given = new Set(methods.flatMap((method) => facts[method].errors))
    return defs[name].enum.filter((code) => !shared.has(code) && !given.has(code))
  })
}

export function withoutListedErrors(facts) {
  return Object.keys(facts).filter((method) => facts[method].errors === undefined)
}

export function changesWithoutRequestId(facts) {
  return Object.keys(facts).filter(
    (method) => facts[method].changes && !facts[method].requestId,
  )
}

export function typescriptMethodRules(facts, { ordinaryMs, travelMs }) {
  const rows = Object.entries(facts)
    .filter(
      ([, { changes, repeat, requestId, errors, answeredWithin }]) =>
        !changes ||
        repeat !== "once" ||
        requestId ||
        errors !== undefined ||
        answeredWithin !== undefined,
    )
    .map(
      ([method, { anyErrorDetails: _, ...rule }]) =>
        `  ${JSON.stringify(method)}: ${JSON.stringify(rule)},`,
    )
  return `/** What a caller may do about a method when its answer is lost. */
export interface ProductMethodRule {
  readonly changes: boolean
  readonly repeat: "safe" | "remembered" | "once"
  /** Whether the change carries the id of its call. An id that names an earlier request stays in the params. */
  readonly requestId: boolean
  /** The codes this method adds to the ones any method may be refused with. Missing when they are not listed yet. */
  readonly errors?: readonly string[]
  /** How long the gateway may work on it. Missing when that is the ordinary time. */
  readonly answeredWithin?: ProductTimeLimit
}

/** A time that holds for every call, only for a call that has one of the params in "with", or on top of the seconds a param says. */
export interface ProductTimeLimit {
  readonly ms: number
  readonly with?: readonly string[]
  readonly plusSeconds?: string
}

/** The time the gateway has for a method that names none, and how much longer than the gateway a client waits. */
export const productTimeLimits = { ordinaryMs: ${ordinaryMs}, travelMs: ${travelMs} } as const

/** A method missing here changes something, may happen twice when repeated and takes no request id. Its errors are not listed yet, and it has the ordinary time. */
export const productMethodRules: { readonly [method: string]: ProductMethodRule } = {
${rows.join("\n")}
}
`
}
