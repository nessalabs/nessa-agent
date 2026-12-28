const longestTimerMs = 2_147_483_647

export function ownedTimeLimits(timing, budgets) {
  const { passiveReadTiming, mcpAppCallTiming, mcpServerInspect } = timing
  const deletionMs = budgets.deletion.worstCaseMs + budgets.client.marginMs
  return {
    passiveRead: passiveReadTiming.readTimeoutMs + passiveReadTiming.deliveryTimeoutMs,
    appCall: mcpAppCallTiming.callDeadlineMs,
    serverInspection: mcpServerInspect.requestDeadlineMs,
    chatDeletion: deletionMs,
    workspaceStart: budgets.workspace.connectMs + deletionMs,
  }
}

export function commonTimeLimits(declared) {
  const names = ["ordinarySeconds", "travelSeconds"]
  if (!declared || Object.keys(declared).sort().join() !== names.join())
    throw new Error(`timeLimits must say ${names.join(" and ")}`)
  for (const name of names)
    if (!Number.isSafeInteger(declared[name]) || declared[name] <= 0)
      throw new Error(`timeLimits: ${name} must be a whole number of seconds`)
  return {
    ordinaryMs: declared.ordinarySeconds * 1000,
    travelMs: declared.travelSeconds * 1000,
  }
}

export function answeredWithin(
  declared,
  { owned, common, takes, required, lane, refuse },
) {
  if (declared === undefined) {
    if (lane === "appCalls")
      refuse("the gateway stops an app's call at its limit, so say answeredWithin")
    return undefined
  }
  const bare = typeof declared !== "object" || declared === null
  const { limit, with: params, plus, ...rest } = bare ? { limit: declared } : declared
  if (Object.keys(rest).length)
    refuse(`answeredWithin has unknown field ${Object.keys(rest)[0]}`)
  let ms
  if (typeof limit === "string") {
    if (!Object.hasOwn(owned, limit)) refuse(`answeredWithin names no limit ${limit}`)
    ms = owned[limit]
  } else {
    ms = limit * 1000
    if (!Number.isSafeInteger(limit) || ms <= common.ordinaryMs)
      refuse("answeredWithin must be longer than the ordinary limit, in whole seconds")
  }
  if (!bare && (params === undefined) === (plus === undefined))
    refuse("answeredWithin depends on one thing: with or plus")
  let longestMs = ms
  if (params !== undefined) {
    if (!Array.isArray(params) || params.length === 0)
      refuse("answeredWithin with is a list of params")
    for (const name of params)
      if (!Object.hasOwn(takes, name) || required.includes(name))
        refuse(`${name} is not a param a call can leave out`)
  }
  if (plus !== undefined) {
    if (
      !Object.hasOwn(takes, plus) ||
      !required.includes(plus) ||
      takes[plus].type !== "integer" ||
      !(takes[plus].minimum >= 0) ||
      !Number.isSafeInteger(takes[plus].maximum)
    )
      refuse(`${plus} is not a required number of seconds with a maximum`)
    longestMs += takes[plus].maximum * 1000
  }
  if (longestMs + common.travelMs > longestTimerMs)
    refuse("answeredWithin is longer than a timer can wait")
  return {
    ms,
    ...(params === undefined ? {} : { with: params }),
    ...(plus === undefined ? {} : { plusSeconds: plus }),
  }
}

export function rustTimeLimit(within) {
  if (within === undefined) return "TimeLimit::Ordinary"
  const limit = `Duration::from_millis(${within.ms})`
  if (within.with !== undefined)
    return `TimeLimit::With(&[${within.with.map((name) => JSON.stringify(name)).join(", ")}], ${limit})`
  if (within.plusSeconds !== undefined)
    return `TimeLimit::Plus(${JSON.stringify(within.plusSeconds)}, ${limit})`
  return `TimeLimit::Always(${limit})`
}
