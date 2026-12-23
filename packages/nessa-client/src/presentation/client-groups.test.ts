import { expect, expectTypeOf, it, vi } from "vitest"
import { internalMethods, productGroups } from "../generated/product-groups.js"
import type { ProductMethods } from "../generated/product-methods.js"
import { ProductMethod } from "../generated/product.js"
import type { ParamsOf, Requester } from "../ports/requester.js"
import { clientGroups, type ClientGroups } from "./client-groups.js"

type AnyCall = (params?: unknown, options?: unknown) => Promise<unknown>

function client() {
  const answer = { answered: true }
  const request = vi.fn(async (..._sent: unknown[]) => answer)
  const groups = clientGroups({ request } as unknown as Requester<ProductMethods>)
  const calls = Object.entries(groups).flatMap(([group, actions]) =>
    Object.entries(actions).map(([action, call]) => ({
      name: `${group}.${action}`,
      call: call as AnyCall,
      method: (productGroups as Record<string, Record<string, string>>)[group]![action]!,
    })),
  )
  return { answer, request, groups, calls }
}

it("[GROUPS-001|test|every-method-once] reaches every method from exactly one call, or lists it as internal", async () => {
  const { request, calls } = client()
  for (const { call } of calls) await call({})
  const reached = request.mock.calls.map(([method]) => method)
  expect([...reached, ...Object.keys(internalMethods)].sort()).toEqual(
    Object.values(ProductMethod).sort(),
  )
})

it("[GROUPS-002|test|sends-its-method] sends its method with exactly the params and options given", async () => {
  const { answer, request, calls } = client()
  for (const { name, call, method } of calls) {
    const params = { of: name }
    const options = { timeoutMs: 1 }
    expect(await call(params, options), name).toBe(answer)
    expect(request.mock.lastCall, name).toEqual([method, params, options])
    expect(request.mock.lastCall![1], name).toBe(params)
    expect(request.mock.lastCall![2], name).toBe(options)
  }
  expect(request).toHaveBeenCalledTimes(calls.length)
})

it("[GROUPS-002|test|no-parameters] sends empty params when a call needs none", async () => {
  const { request, groups } = client()
  await groups.connection.getGatewayHealth()
  expect(request).toHaveBeenLastCalledWith("server.health", {}, undefined)
})

it("[GROUPS-002|test|cannot-be-changed] cannot be changed by who holds it", () => {
  const { groups } = client()
  expect(Object.isFrozen(groups)).toBe(true)
  expect(Object.values(groups).every(Object.isFrozen)).toBe(true)
})

it("[GROUPS-003|test|wrong-call] does not compile a wrong call", () => {
  type Send = ClientGroups["sessions"]["send"]
  expectTypeOf<Parameters<Send>[0]>().toEqualTypeOf<
    ProductMethods["conversation.send"]["params"]
  >()
  expectTypeOf<Awaited<ReturnType<Send>>>().toEqualTypeOf<
    ProductMethods["conversation.send"]["result"]
  >()
  type Loose = {
    [M in keyof ProductMethods]: { colour: "red" } extends ParamsOf<ProductMethods, M>
      ? M
      : never
  }[keyof ProductMethods]
  expectTypeOf<Loose>().toEqualTypeOf<never>()
  const never = (groups: ClientGroups) => {
    void groups.sessions.get({ conversationId: "c" })
    // @ts-expect-error: no such group
    void groups.conversation
    // @ts-expect-error: no such action
    void groups.sessions.fetch
    // @ts-expect-error: following has its own form
    void groups.sessions.follow
    // @ts-expect-error: the parameters are needed
    void groups.sessions.get()
    // @ts-expect-error: no such field
    void groups.sessions.get({ conversationId: "c", colour: "red" })
    // @ts-expect-error: this method has no request ID
    void groups.sessions.get({ conversationId: "c" }, { requestId: "r" })
  }
  expect(never).toBeTypeOf("function")
})
