const adjectives = ["Received", "Saved", "Settled"]

const retiredWords = /conversation|channel|execution|subscri|chat|thread|mimeType|^appId/i

const upper = (word) => word[0].toUpperCase() + word.slice(1)
const own = (record, key) => (Object.hasOwn(record, key) ? record[key] : undefined)

export function wordsOf(name, verbs) {
  const [noun, action, ...more] = name.split(".")
  if (!noun || !action || more.length) return undefined
  const verb = Object.keys(verbs)
    .filter(
      (candidate) =>
        action === candidate ||
        (action.startsWith(candidate) && /[A-Z]/.test(action[candidate.length])),
    )
    .sort((left, right) => right.length - left.length)[0]
  return verb && { noun, verb, rest: action.slice(verb.length) }
}

export function clientCall(name, { nouns, verbs }) {
  const words = wordsOf(name, verbs)
  const noun = words && own(nouns, words.noun)
  if (!noun) return undefined
  const { verb, rest } = words
  if (words.noun === noun.client) return `${noun.client}.${verb}${rest}`
  const subject = upper(
    verb === "list" ||
      (!rest && (verb === "find" || verb === "follow" || verb === "unfollow"))
      ? noun.many
      : noun.one,
  )
  if (adjectives.includes(rest)) return `${noun.client}.${verb}${rest}${subject}`
  if (verb === "list" && rest) return `${noun.client}.list${upper(noun.one)}${rest}`
  return `${noun.client}.${verb}${subject}${rest}`
}

export function fieldsOf(schema) {
  const found = new Set()
  const visit = (node) => {
    if (Array.isArray(node)) return node.forEach(visit)
    if (node === null || typeof node !== "object") return
    for (const [key, value] of Object.entries(node)) {
      if (key === "properties" && value && typeof value === "object") {
        for (const [name, property] of Object.entries(value)) {
          found.add(name)
          visit(property)
        }
      } else if (key !== "enum" && key !== "const") visit(value)
    }
  }
  visit(schema)
  return found
}

function differences(have, want, what, add) {
  for (const name of want)
    if (!have.has(name)) add(`${what} ${name} has no row in names.json`)
  for (const name of have)
    if (!want.has(name)) add(`names.json has a row for ${what} ${name}, which is gone`)
}

function rows({ names, manifest }, add) {
  const rowsFor = (what, table, listed) =>
    differences(new Set(Object.keys(table)), new Set(Object.keys(listed)), what, add)
  rowsFor("method", names.methods, manifest.methods)
  rowsFor("event", names.events, manifest.events)
}

function unique({ names }, add) {
  const byCall = new Map()
  for (const [method, { client }] of Object.entries(names.methods))
    byCall.set(client, [...(byCall.get(client) ?? []), method])
  for (const [client, methods] of byCall)
    if (methods.length > 1)
      add(`client calls of ${methods.join(", ")} would all be called ${client}`)
}

function wording({ names, manifest, definitions }, add) {
  const { nouns, verbs } = names
  const areaOf = new Map(
    Object.entries(names.areas).flatMap(([area, groups]) =>
      groups.map((group) => [group, area]),
    ),
  )
  for (const [noun, { area, client }] of Object.entries(nouns))
    if (areaOf.get(client) !== area)
      add(`noun ${noun} is in ${area}, but its client group ${client} is not`)
  for (const [method, row] of Object.entries(names.methods)) {
    const words = wordsOf(method, verbs)
    const noun = words && own(nouns, words.noun)
    if (!noun) {
      add(`${method} is not a listed noun with a listed verb`)
      continue
    }
    if (row.area !== noun.area) add(`${method} belongs to ${noun.area}, not ${row.area}`)
    const call = clientCall(method, names)
    if (row.client !== call)
      add(`${method}: the client call is ${call}, not ${row.client}`)
    const answer = own(manifest.methods, method)?.result
    if (words.verb === "list" && !own(definitions, answer)?.properties?.items)
      add(`${method} lists, but its answer has no items`)
  }
  const usedVerbs = new Set(
    Object.keys(names.methods).map((method) => wordsOf(method, verbs)?.verb),
  )
  for (const verb of Object.keys(verbs))
    if (!usedVerbs.has(verb)) add(`verb ${verb} is explained but no method uses it`)
  for (const [event, row] of Object.entries(names.events)) {
    const [noun, what] = event.split(".")
    if (own(nouns, noun)?.area !== row.area || !/(ed|Ended)$/.test(what ?? ""))
      add(`event ${event} is not a noun and something that happened`)
  }
  const words = []
  for (const [type, schema] of Object.entries(definitions)) {
    words.push([`type ${type}`, type])
    for (const field of fieldsOf(schema)) words.push([`field ${type}.${field}`, field])
    for (const value of schema.enum ?? []) words.push([`value ${type} ${value}`, value])
    for (const [field, property] of Object.entries(schema.properties ?? {}))
      for (const value of property.enum ?? [])
        words.push([`value ${type}.${field} ${value}`, value])
  }
  for (const [what, name] of words)
    if (retiredWords.test(String(name))) add(`${what} keeps a retired word`)
}

function shapes({ names, manifest, definitions }, add) {
  for (const method of Object.keys(names.methods)) {
    const definition = own(definitions, own(manifest.methods, method)?.params)
    const keeps =
      readingVerbs.has(wordsOf(method, names.verbs)?.verb) &&
      Boolean(definition) &&
      fieldsOf(definition).has("requestId")
    if (keeps !== Object.hasOwn(names.ownRequestIds, method))
      add(
        `${method}: a read names an earlier request ofRequestId; ownRequestIds says why not`,
      )
  }
  const typesOf = (part) =>
    new Set(
      Object.values(manifest.methods)
        .flatMap((method) => method[part] ?? [])
        .filter((type) => Object.hasOwn(definitions, type)),
    )
  for (const type of typesOf("params"))
    for (const field of Object.keys(definitions[type].properties ?? {})) {
      const place = `${type}.${field}`
      const bare = /^(version|revision|baseRev|change)$/.test(field)
      if (/^expected[A-Z]/.test(field) || /^(cursor|pageSize)$/.test(field))
        add(`field ${place}: a guard is if…, a page is after and limit`)
      if (bare !== Object.hasOwn(names.notGuards, place))
        add(`field ${place}: a guard is called if…, or notGuards says why not`)
    }
  for (const type of typesOf("result"))
    if (Object.hasOwn(definitions[type].properties ?? {}, "cursor"))
      add(`field ${type}.cursor: an answer goes on with next, a change with place`)
  for (const [type, schema] of Object.entries(definitions))
    for (const [field, value] of Object.entries(schema.properties ?? {})) {
      const whole = value.type === "integer" || value.type?.includes?.("integer")
      if (/(At|^at)$/.test(field) && whole)
        add(`field ${type}.${field}: a moment ends in AtMs or AtSeconds`)
      const [, said] = /(?:At|^at)(Ms|Seconds)$/.exec(field) ?? []
      if (!said || !whole) continue
      const unit = /millisecond|second/i.exec(value.description ?? "")?.[0].toLowerCase()
      const ending = { millisecond: "Ms", second: "Seconds" }[unit]
      if (ending && said !== ending) add(`field ${type}.${field} is in ${unit}s`)
    }
}

const readingVerbs = new Set([
  "get",
  "list",
  "find",
  "search",
  "read",
  "follow",
  "unfollow",
  "check",
  "review",
  "prepare",
])

function rights({ names, manifest }, add) {
  const used = new Set()
  for (const [method, row] of Object.entries(names.methods)) {
    const grant = own(manifest.methods, method)?.grant ?? null
    if ((grant === null) !== (row.permission === null))
      add(`${method}: a method has a permission exactly when it has a grant`)
    if (row.permission === null) continue
    used.add(row.permission)
    if (!Object.hasOwn(names.permissions, row.permission))
      add(`${method}: ${row.permission} is not a listed permission`)
    const words = wordsOf(method, names.verbs)
    if (!words) continue
    const [subject, right] = row.permission.split(".")
    const noun = own(names.nouns, words.noun)
    const subjects = noun?.permission ? [noun.permission] : [words.noun, noun?.client]
    if (!subjects.includes(subject) && row.permission !== names.paired.permission)
      add(`${row.permission} is not about ${method}`)
    const reads = ["read", "history"].includes(right)
    const unexpected = right !== "manage" && reads !== readingVerbs.has(words.verb)
    if (unexpected !== Object.hasOwn(names.unexpectedRights, method))
      add(`${row.permission} for ${method}; unexpectedRights says why, or goes`)
  }
  for (const permission of Object.keys(names.permissions))
    if (!used.has(permission)) add(`permission ${permission} has no method`)
}

function namedAgain({ names, manifest, namedAgain: found }, add) {
  for (const [file, methods] of Object.entries(names.namedAgain)) {
    const asked = methods.map((method) => own(manifest.methods, method)?.grant)
    const named = found[file].filter(
      (permission) => holderOf(names, permission) === "manage",
    )
    differences(new Set(asked), new Set(named), `permission named in ${file}`, add)
  }
}

const holderOf = (names, permission) => own(names.permissions, permission)?.holder

function holders({ names, manifest, policy, policyActions, paired, secondChecks }, add) {
  for (const [method, { permission }] of Object.entries(names.methods)) {
    const grant = own(manifest.methods, method)?.grant
    if (!grant || !permission) continue
    if (grant !== permission)
      add(`${method}: ${permission} is not what the method asks for, ${grant}`)
    if (!own(policy, grant)) add(`${method}: the policy never permits ${grant}`)
  }
  for (const [file, actions] of Object.entries(names.secondChecks))
    for (const [action, permission] of Object.entries(actions))
      if (
        !Object.hasOwn(names.permissions, permission) &&
        own(names.policyChecks, action) !== permission
      )
        add(`secondChecks ${file}: ${permission} is not listed`)
  const asked = (checks) =>
    new Set(
      Object.entries(checks).flatMap(([file, actions]) =>
        Object.keys(actions).map((action) => `${file} ${action}`),
      ),
    )
  differences(asked(names.secondChecks), asked(secondChecks), "second check", add)
  if (!Object.hasOwn(names.permissions, names.paired.permission))
    add(`paired: ${names.paired.permission} is not listed`)
  differences(new Set(names.paired.reads), paired.reads, "paired read", add)
  differences(new Set(names.paired.commands), paired.commands, "paired command", add)
  const grants = new Set(Object.values(manifest.methods).map(({ grant }) => grant))
  for (const action of policyActions)
    if (!grants.has(action) && !Object.hasOwn(names.policyChecks, action))
      add(`policy action ${action} has no row in names.json`)
  for (const action of Object.keys(names.policyChecks))
    if (!policyActions.includes(action)) add(`policy action ${action} is gone`)
}

function plugins({ names, manifest, calls, programs }, add) {
  for (const [method, row] of Object.entries(names.methods)) {
    if (row.right === null) continue
    const [subject, ...rest] = row.right.split(".")
    if (!/^(read|change)(\.everywhere)?$/.test(rest.join(".")))
      add(`${method}: ${row.right} is not a right to read or to change`)
    if (row.permission?.split(".")[0] !== subject)
      add(`${method}: the right ${row.right} and ${row.permission} name two groups`)
    const access = row.permission?.split(".")[1]
    const apart = ["read", "change"].includes(access) && access !== rest[0]
    if (apart !== Object.hasOwn(names.rightsApart, method))
      add(
        `${method}: ${row.right} beside ${row.permission}; rightsApart says why, or goes`,
      )
  }
  for (const [method, row] of Object.entries(names.methods)) {
    const right = own(manifest.methods, method)?.right ?? null
    if (row.right !== right) add(`${method}: its right is ${right}, not ${row.right}`)
  }
  const files = Object.values(names.callers).map(({ file }) => file)
  for (const program of programs)
    if (!files.some((file) => file === program || file.startsWith(`${program}/`)))
      add(`${program} is not among the callers`)
  for (const [method, row] of Object.entries(names.methods)) {
    const callers = [...calls].filter(([, used]) => used.has(method)).map(([by]) => by)
    if ([...(row.calledBy ?? [])].sort().join() !== callers.sort().join())
      add(`${method}: is called by [${callers}], the table says [${row.calledBy ?? []}]`)
  }
  for (const [caller, { how }] of Object.entries(names.callers)) {
    const used = calls.get(caller) ?? new Set()
    if (!used.size) add(`${caller} calls nothing the check can see`)
    if (how !== "plugin page") continue
    for (const method of used)
      if (own(names.methods, method)?.right === null)
        add(`${caller} calls ${method}, which plugins cannot`)
  }
}

export function namesProblems(input) {
  const problems = []
  const add = (problem) => problems.push(problem)
  for (const rule of [
    rows,
    unique,
    wording,
    shapes,
    rights,
    holders,
    namedAgain,
    plugins,
  ])
    rule(input, add)
  return problems
}

function restOfBlock(source, from) {
  let depth = 0
  for (let at = from; at < source.length; at += 1) {
    if (source[at] === "{") depth += 1
    if (source[at] === "}" && --depth < 0) return source.slice(from, at)
  }
  return source.slice(from)
}

export function callsIn(source, methods, flat = {}, byTopic = {}) {
  const found = new Set()
  for (const [, name] of source.matchAll(/["'`]([a-zA-Z]+(?:\.[a-zA-Z]+)+)["'`]/g))
    if (methods.has(name)) found.add(name)
  if (/nessa\/open|\bnessa\.open\(|\.open\(\{\s*kind:/.test(source))
    found.add("window.show")
  const methodOf = (group, call) => own(byTopic, `${group}.${call}`)
  for (const [, group, call] of source.matchAll(/\bclient\.(\w+)\.(\w+)\(/g)) {
    const method = methodOf(group, call)
    if (!method)
      throw new Error(`client.${group}.${call}() is not a method the check knows`)
    found.add(method)
  }
  for (const { 0: whole, 1: taken, index } of source.matchAll(
    /\{([^{}]*)\}\s*=\s*[\w.]*\bclient\b/g,
  )) {
    const inScope = restOfBlock(source, index + whole.length)
    for (const part of taken.split(",").filter((text) => text.trim())) {
      const [group, name = group] = part.split(":").map((text) => text.trim())
      if (!/^\w+$/.test(group) || !/^\w+$/.test(name))
        throw new Error(`{ ${part.trim()} } = client is not a form the check reads`)
      const calls = [...inScope.matchAll(new RegExp(`\\b${name}\\.(\\w+)\\(`, "g"))]
        .map(([, call]) => methodOf(group, call))
        .filter((method) => method !== undefined)
      if (!calls.length)
        throw new Error(`{ ${group} } = client leads to no method the check knows`)
      for (const method of calls) found.add(method)
    }
  }
  for (const [, call] of source.matchAll(/\bclient\.(\w+)\(/g)) {
    if (call === "close" || call === "onClose") continue
    if (!Object.hasOwn(flat, call))
      throw new Error(`client.${call}() is not a call the check knows`)
    for (const method of flat[call]) found.add(method)
  }
  return found
}
