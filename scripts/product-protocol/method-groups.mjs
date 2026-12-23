import { clientCall } from "./names.mjs"

const following = /^follows\.|\.(follow|unfollow|getFollowPage)(?![a-z])/

export function methodGroups({ methods, handshakeMethod, names }) {
  const groups = {}
  const internal = {}
  const plugins = {}
  for (const [method, { right }] of Object.entries(methods)) {
    const name = names.methods[method]?.name ?? method
    if (method === handshakeMethod || following.test(name)) {
      if (right !== undefined)
        throw new Error(`Method ${method} is open to plugins, but no group has it`)
      internal[method] = method === handshakeMethod ? "handshake" : "following"
      continue
    }
    const call = clientCall(name, names)
    if (!call) throw new Error(`Method ${method}: ${name} is not a noun with a verb`)
    const [group, action] = call.split(".")
    const calls = (groups[group] ??= {})
    if (Object.hasOwn(calls, action))
      throw new Error(`${calls[action]} and ${method} would both be ${call}`)
    calls[action] = method
    if (right !== undefined) (plugins[group] ??= {})[action] = method
  }
  return { groups, plugins, internal }
}

const table = (groups) =>
  `{ ${Object.entries(groups)
    .map(([group, calls]) => `${group}: ${JSON.stringify(calls)}`)
    .join(", ")} } as const`

export function typescriptGroups({ groups, plugins, internal }) {
  return `/** Every call of the client by its group, with the method it sends. */
export const productGroups = ${table(groups)}

/** The calls a plugin may make: the methods that name a right. */
export const pluginGroups = ${table(plugins)}

/** The methods no group has, and what uses them. */
export const internalMethods = ${JSON.stringify(internal)} as const
`
}
