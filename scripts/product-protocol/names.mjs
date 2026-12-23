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

export function valuesOf(definition, field) {
  const found = new Set()
  const visit = (node, at) => {
    if (Array.isArray(node)) for (const part of node) visit(part, at)
    else if (node && typeof node === "object")
      for (const [key, part] of Object.entries(node))
        if (key === "properties")
          for (const [name, inner] of Object.entries(part)) visit(inner, name)
        else if (key === "enum" && at === field)
          for (const value of part) found.add(value)
        else if (key === "const" && at === field) found.add(part)
        else visit(part, at)
  }
  visit(definition, undefined)
  return found
}

function differences(have, want, what, add) {
  for (const name of want)
    if (!have.has(name)) add(`${what} ${name} has no row in names.json`)
  for (const name of have)
    if (!want.has(name)) add(`names.json has a row for ${what} ${name}, which is gone`)
}

function rows({ names, manifest, definitions }, add) {
  const methods = new Set(Object.keys(manifest.methods))
  differences(new Set(Object.keys(names.methods)), methods, "method", add)
  differences(
    new Set(Object.keys(names.events)),
    new Set(Object.keys(manifest.events)),
    "event",
    add,
  )
  for (const name of Object.keys(names.undeclaredEvents))
    if (Object.hasOwn(manifest.events, name))
      add(`event ${name} is declared now: move its row to events`)
  for (const name of Object.keys(names.comingMethods))
    if (methods.has(name)) add(`method ${name} has come: move its row to methods`)
  for (const name of Object.keys(names.moving))
    if (!methods.has(name) && !Object.hasOwn(manifest.events, name))
      add(`${name} was moving and is gone: drop its line from moving`)
  for (const type of Object.keys(names.types))
    if (!Object.hasOwn(definitions, type)) add(`type ${type} is not in the schema`)
  for (const [type, fields] of Object.entries(names.fields)) {
    const known = fieldsOf(own(definitions, type) ?? {})
    for (const field of Object.keys(fields))
      if (!known.has(field)) add(`field ${type}.${field} is not in the schema`)
  }
  for (const [place, values] of [
    ...Object.entries(names.errors),
    ...Object.entries(names.values),
  ]) {
    const [type, field] = place.split(".")
    const held = valuesOf(own(definitions, type), field)
    for (const value of Object.keys(values))
      if (!held.has(value)) add(`value ${place} ${value} is not in the schema`)
  }
}

function sharedNames(pairs, merged, what, add) {
  const byNew = new Map()
  for (const [today, next] of pairs)
    byNew.set(next, (byNew.get(next) ?? new Set()).add(today))
  for (const [next, today] of byNew) {
    if (today.size < 2) continue
    const listed = own(merged, next) ?? []
    if (
      listed.length !== today.size ||
      ![...today].every((name) => listed.includes(name))
    )
      add(`${what} ${[...today].join(", ")} would all be called ${next}`)
  }
}

function unique({ names, definitions }, add) {
  const methods = Object.entries({ ...names.methods, ...names.comingMethods })
  sharedNames(
    methods.map(([today, { name }]) => [today, name]),
    names.mergedMethods,
    "methods",
    add,
  )
  sharedNames(
    methods.map(([today, { client }]) => [today, client]),
    names.mergedMethods,
    "client calls of",
    add,
  )
  sharedNames(
    Object.entries({ ...names.events, ...names.undeclaredEvents }).map(
      ([today, { name }]) => [today, name],
    ),
    {},
    "events",
    add,
  )
  sharedNames(
    Object.keys(definitions).map((type) => [type, own(names.types, type) ?? type]),
    {},
    "types",
    add,
  )
  const codes = []
  for (const [type, schema] of Object.entries(definitions)) {
    const renamed = own(names.fields, type) ?? {}
    const visit = (node) => {
      if (Array.isArray(node)) return node.forEach(visit)
      if (node === null || typeof node !== "object") return
      const { properties } = node
      if (properties && typeof properties === "object")
        sharedNames(
          Object.keys(properties).map((field) => [field, own(renamed, field) ?? field]),
          {},
          `fields of ${type}:`,
          add,
        )
      Object.values(node).forEach(visit)
    }
    visit(schema)
    const values = own(names.values, type)
    if (values)
      sharedNames(
        schema.enum.map((value) => [value, own(values, value) ?? value]),
        {},
        `values of ${type}:`,
        add,
      )
    if (type.endsWith("ErrorCode"))
      for (const code of schema.enum ?? [])
        codes.push([code, own(own(names.errors, type) ?? {}, code) ?? code])
  }
  sharedNames(
    codes.filter(([, code]) => !Object.hasOwn(names.sharedErrors, code)),
    names.mergedErrors,
    "error codes",
    add,
  )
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
  for (const [today, row] of Object.entries({
    ...names.methods,
    ...names.comingMethods,
  })) {
    const words = wordsOf(row.name, verbs)
    const noun = words && own(nouns, words.noun)
    if (!noun) {
      add(`${today}: ${row.name} is not a listed noun with a listed verb`)
      continue
    }
    if (row.area !== noun.area)
      add(`${today}: ${row.name} belongs to ${noun.area}, not ${row.area}`)
    const call = clientCall(row.name, names)
    if (row.client !== call)
      add(`${today}: the client call is ${call}, not ${row.client}`)
    if (!Object.hasOwn(manifest.methods, today)) continue
    const answer = manifest.methods[today].result
    const answered = Object.keys(own(definitions, answer)?.properties ?? {}).map(
      (field) => own(own(names.fields, answer) ?? {}, field) ?? field,
    )
    if (words.verb === "list" && !answered.includes("items"))
      add(`${today}: ${row.name} lists, but its answer has no items`)
  }
  const usedVerbs = new Set(
    Object.values({ ...names.methods, ...names.comingMethods }).map(
      ({ name }) => wordsOf(name, verbs)?.verb,
    ),
  )
  for (const verb of Object.keys(verbs))
    if (!usedVerbs.has(verb)) add(`verb ${verb} is explained but no method uses it`)
  for (const [today, row] of Object.entries({
    ...names.events,
    ...names.undeclaredEvents,
  })) {
    const [noun, what] = row.name.split(".")
    if (own(nouns, noun)?.area !== row.area || !/(ed|Ended)$/.test(what ?? ""))
      add(`event ${today}: ${row.name} is not a noun and something that happened`)
  }
  const final = []
  for (const [type, schema] of Object.entries(definitions)) {
    final.push([`type ${type}`, own(names.types, type) ?? type])
    for (const field of fieldsOf(schema))
      final.push([
        `field ${type}.${field}`,
        own(own(names.fields, type) ?? {}, field) ?? field,
      ])
    for (const value of ["AppCapability", "AppRight"].includes(type)
      ? []
      : (schema.enum ?? []))
      final.push([
        `value ${type} ${value}`,
        own(own(names.errors, type) ?? {}, value) ??
          own(own(names.values, type) ?? {}, value) ??
          value,
      ])
    for (const [field, property] of Object.entries(schema.properties ?? {}))
      for (const value of property.enum ?? [])
        final.push([
          `value ${type}.${field} ${value}`,
          own(own(names.values, `${type}.${field}`) ?? {}, value) ?? value,
        ])
  }
  for (const [what, name] of final)
    if (retiredWords.test(String(name))) add(`${what} keeps a retired word: ${name}`)
}

function shapes({ names, manifest, definitions }, add) {
  for (const [today, row] of Object.entries(names.methods)) {
    const params = own(manifest.methods, today)?.params
    const definition = params && own(definitions, params)
    const fromEarlier = own(own(names.fields, params) ?? {}, "requestId")
    const keeps =
      readingVerbs.has(wordsOf(row.name, names.verbs)?.verb) &&
      Boolean(definition) &&
      fieldsOf(definition).has("requestId") &&
      !fromEarlier
    if (keeps !== Object.hasOwn(names.ownRequestIds, today))
      add(
        `${today}: a read names an earlier request ofRequestId; ownRequestIds says why not`,
      )
  }
  const nameOf = (type, field) => own(own(names.fields, type) ?? {}, field) ?? field
  const typesOf = (part) =>
    new Set(
      Object.values(manifest.methods)
        .flatMap((method) => method[part] ?? [])
        .filter((type) => Object.hasOwn(definitions, type)),
    )
  for (const type of typesOf("params"))
    for (const field of Object.keys(definitions[type].properties ?? {})) {
      const name = nameOf(type, field)
      const place = `${type}.${field}`
      const bare = /^(version|revision|baseRev|change)$/.test(name)
      if (/^expected[A-Z]/.test(name) || /^(cursor|pageSize)$/.test(name))
        add(`field ${place}: a guard is if…, a page is after and limit`)
      if (bare !== Object.hasOwn(names.notGuards, place))
        add(`field ${place}: ${name} is a guard, called if…, or notGuards says why not`)
    }
  for (const type of typesOf("result"))
    for (const field of Object.keys(definitions[type].properties ?? {}))
      if (nameOf(type, field) === "cursor")
        add(`field ${type}.${field}: an answer goes on with next, a change with place`)
  for (const [type, schema] of Object.entries(definitions))
    for (const [field, value] of Object.entries(schema.properties ?? {})) {
      const whole = value.type === "integer" || value.type?.includes?.("integer")
      if (!/(At|^at)$/.test(field) || !whole) continue
      const unit = /millisecond|second/i.exec(value.description ?? "")?.[0].toLowerCase()
      const ending = { millisecond: "Ms", second: "Seconds" }[unit]
      if (!ending) add(`field ${type}.${field}: its description names no unit`)
      else if (nameOf(type, field) !== `${field}${ending}`)
        add(`field ${type}.${field} is in ${unit}s and is called ${nameOf(type, field)}`)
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
  for (const [today, row] of Object.entries(names.methods)) {
    const grant = own(manifest.methods, today)?.grant ?? null
    if ((grant === null) !== (row.permission === null))
      add(`${today}: a method has a permission exactly when it has a grant`)
    if (row.permission === null) continue
    used.add(row.permission)
    if (!Object.hasOwn(names.permissions, row.permission))
      add(`${today}: ${row.permission} is not a listed permission`)
    const words = wordsOf(row.name, names.verbs)
    if (!words) continue
    const [subject, right] = row.permission.split(".")
    const noun = own(names.nouns, words.noun)
    const subjects = noun?.permission ? [noun.permission] : [words.noun, noun?.client]
    if (!subjects.includes(subject) && row.permission !== names.paired.permission)
      add(`${today}: ${row.permission} is not about ${row.name}`)
    const reads = ["read", "history"].includes(right)
    const unexpected = right !== "manage" && reads !== readingVerbs.has(words.verb)
    if (unexpected !== Object.hasOwn(names.unexpectedRights, today))
      add(
        `${today}: ${row.permission} for ${row.name}; unexpectedRights says why, or goes`,
      )
  }
  for (const [today, { permission }] of Object.entries(names.comingMethods)) {
    used.add(permission)
    if (!Object.hasOwn(names.permissions, permission))
      add(`${today}: ${permission} is not a listed permission`)
  }
  for (const permission of Object.keys(names.permissions))
    if (!used.has(permission)) add(`permission ${permission} has no method`)
}

function holders({ names, manifest, policy, policyActions, paired, secondChecks }, add) {
  const conditions = new Map()
  for (const [today, row] of Object.entries(names.methods)) {
    const grant = own(manifest.methods, today)?.grant
    const permission = row.permission && own(names.permissions, row.permission)
    if (!grant || !permission) continue
    const rule = own(policy, grant)
    if (!rule) {
      add(`${today}: the policy never permits ${grant}`)
      continue
    }
    const heldWith = permission.heldWith ?? row.permission
    const narrowed = rule.held !== heldWith
    if (narrowed !== Object.hasOwn(names.narrowed, today))
      add(
        `${today}: ${row.permission} comes with ${heldWith}, ` +
          `the method with ${rule.held}; narrowed must say so exactly then`,
      )
    if (narrowed) continue
    const known = conditions.get(row.permission) ?? rule.conditions
    conditions.set(row.permission, known)
    if (known !== rule.conditions)
      add(`${today}: ${row.permission} has methods the policy decides in another way`)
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
  const newRight = (right) => {
    const [group, ...rest] = right.split(".")
    return [own(names.rightGroups, group) ?? group, ...rest].join(".")
  }
  for (const [today, row] of Object.entries({
    ...names.methods,
    ...names.comingMethods,
  })) {
    if (row.right === null) continue
    const [subject, ...rest] = row.right.split(".")
    if (!/^(read|change)(\.everywhere)?$/.test(rest.join(".")))
      add(`${today}: ${row.right} is not a right to read or to change`)
    if (row.permission?.split(".")[0] !== subject)
      add(`${today}: the right ${row.right} and ${row.permission} name two groups`)
    const access = row.permission?.split(".")[1]
    const apart = ["read", "change"].includes(access) && access !== rest[0]
    if (apart !== Object.hasOwn(names.rightsApart, today))
      add(
        `${today}: ${row.right} beside ${row.permission}; rightsApart says why, or goes`,
      )
  }
  if (manifest.rightGroups)
    for (const [today, row] of Object.entries(names.methods)) {
      const declared = own(manifest.methods, today)?.right
      const right = declared ? newRight(declared) : null
      if (row.right !== right) add(`${today}: its right is ${right}, not ${row.right}`)
    }
  const files = Object.values(names.callers).map(({ file }) => file)
  for (const program of programs)
    if (!files.some((file) => file === program || file.startsWith(`${program}/`)))
      add(`${program} is not among the callers`)
  for (const [today, row] of Object.entries(names.methods)) {
    const callers = [...calls].filter(([, used]) => used.has(today)).map(([by]) => by)
    if ([...(row.calledBy ?? [])].sort().join() !== callers.sort().join())
      add(`${today}: is called by [${callers}], the table says [${row.calledBy ?? []}]`)
  }
  for (const [caller, { how }] of Object.entries(names.callers)) {
    const used = calls.get(caller) ?? new Set()
    if (!used.size) add(`${caller} calls nothing the check can see`)
    if (how !== "plugin page") continue
    for (const method of used)
      if (
        own(names.methods, method)?.right === null &&
        !Object.hasOwn(names.moving, method)
      )
        add(`${caller} calls ${method}, which plugins cannot`)
  }
}

function sessions({ names, definitions }, add) {
  const both = (what, key, today, next) => {
    if (/session/i.test(today) && /session/i.test(next))
      if (!Object.hasOwn(names.keptSessionWords, key))
        add(`${what} ${today} said session before the rename and still does: ${next}`)
  }
  for (const [today, { name }] of Object.entries({ ...names.methods, ...names.events }))
    both("name", today, today, name)
  for (const [type, schema] of Object.entries(definitions)) {
    both("type", type, type, own(names.types, type) ?? type)
    for (const field of fieldsOf(schema))
      both(
        "field",
        `${type}.${field}`,
        field,
        own(own(names.fields, type) ?? {}, field) ?? field,
      )
    for (const value of schema.enum ?? [])
      both(
        "value",
        value,
        String(value),
        String(
          own(own(names.errors, type) ?? {}, value) ??
            own(own(names.values, type) ?? {}, value) ??
            value,
        ),
      )
  }
}

export function namesProblems(input) {
  const problems = []
  const add = (problem) => problems.push(problem)
  for (const rule of [rows, unique, wording, shapes, rights, holders, plugins, sessions])
    rule(input, add)
  return problems
}

const groupNouns = { appRecords: ["record"] }

function restOfBlock(source, from) {
  let depth = 0
  for (let at = from; at < source.length; at += 1) {
    if (source[at] === "{") depth += 1
    if (source[at] === "}") depth -= 1
    if (depth < 0) return source.slice(from, at)
  }
  return source.slice(from)
}

export function callsIn(source, methods, flat = {}, byTopic = {}) {
  const found = new Set()
  for (const [, name] of source.matchAll(/["'`]([a-zA-Z]+(?:\.[a-zA-Z]+)+)["'`]/g))
    if (methods.has(name)) found.add(name)
  if (/nessa\/open|\bnessa\.open\(|\.open\(\{\s*kind:/.test(source))
    found.add("reference.open")
  const methodOf = (group, call) =>
    own(byTopic, `${group}.${call}`) ??
    [group, group.replace(/s$/, ""), ...(own(groupNouns, group) ?? [])]
      .map((noun) => `${noun}.${call}`)
      .find((name) => methods.has(name))
  for (const [, group, call] of source.matchAll(/\bclient\.(\w+)\.(\w+)\(/g)) {
    const method = methodOf(group, call)
    if (!method)
      throw new Error(`client.${group}.${call}() is not a method the check knows`)
    found.add(method)
  }
  for (const match of source.matchAll(/\{([^{}]*)\}\s*=\s*[\w.]*\bclient\b/g)) {
    const [whole, taken] = match
    const block = restOfBlock(source, match.index + whole.length)
    for (const part of taken.split(",").filter((text) => text.trim())) {
      const [group, name = group] = part.split(":").map((text) => text.trim())
      if (!/^\w+$/.test(group) || !/^\w+$/.test(name))
        throw new Error(`{ ${part.trim()} } = client is not a form the check reads`)
      const calls = [...block.matchAll(new RegExp(`\\b${name}\\.(\\w+)\\(`, "g"))]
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
