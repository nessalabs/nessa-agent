import { clientCall } from "./names.mjs"

const following = /^follows\.|\.(follow|unfollow|getFollowPage)(?![a-z])/

export function methodGroups({ methods, handshakeMethod, names }) {
  const groups = {}
  const internal = {}
  const plugins = {}
  const pluginFollows = {}
  for (const [method, { right, everyCaller }] of Object.entries(methods)) {
    if (method === handshakeMethod || following.test(method)) {
      if (right !== undefined) {
        const call = method === handshakeMethod ? undefined : clientCall(method, names)
        const [group, action] = call?.split(".") ?? []
        if (!action?.startsWith("follow"))
          throw new Error(`Method ${method} is open to plugins, but no group has it`)
        ;(pluginFollows[group] ??= {})[action] = method
      }
      internal[method] = method === handshakeMethod ? "handshake" : "following"
      continue
    }
    const call = clientCall(method, names)
    if (!call) throw new Error(`Method ${method} is not a noun with a verb`)
    const [group, action] = call.split(".")
    const calls = (groups[group] ??= {})
    if (Object.hasOwn(calls, action))
      throw new Error(`${calls[action]} and ${method} would both be ${call}`)
    calls[action] = method
    if (right !== undefined || everyCaller) (plugins[group] ??= {})[action] = method
  }
  return { groups, plugins, pluginFollows, internal }
}

const table = (groups) =>
  `{ ${Object.entries(groups)
    .map(([group, calls]) => `${group}: ${JSON.stringify(calls)}`)
    .join(", ")} } as const`

export function typescriptGroups({ groups, plugins, pluginFollows, internal }) {
  return `/** Every call of the client by its group, with the method it sends. */
export const productGroups = ${table(groups)}

/** The calls a plugin may make: the methods that name a right, or that are every caller's. */
export const pluginGroups = ${table(plugins)}

/** What a plugin may follow: the follows that name a right. */
export const pluginFollows = ${table(pluginFollows)}

/** The methods no group has, and what uses them. */
export const internalMethods = ${JSON.stringify(internal)} as const
`
}
