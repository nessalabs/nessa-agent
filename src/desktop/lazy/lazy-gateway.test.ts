import { describe, expect, it, vi } from "vitest"
import {
  AWS_SETUP_POLL_MS,
  AWS_SIGN_IN_OPENING_POLL_MS,
  AWS_SIGN_IN_POLL_MS,
} from "../devices/adapters/aws-setup-defaults"
import { awsSetupGateway } from "../devices/adapters/aws-setup-gateway"
import { boatGateway } from "../settings/adapters/boat-gateway"
import {
  BOAT_POLL_MS,
  GITHUB_POLL_MS,
  LINKED_DEVICES_POLL_MS,
  LINKED_DEVICES_SWITCH_WAIT_MS,
  MCP_SERVERS_LIMITS,
  NESSA_CLOUD_POLL_MS,
} from "../settings/adapters/gateway-defaults"
import { githubGateway } from "../settings/adapters/github-gateway"
import { linkedDevicesGateway } from "../settings/adapters/linked-devices-gateway"
import { mcpServersGateway } from "../settings/adapters/mcp-servers-gateway"
import { nessaCloudGateway } from "../settings/adapters/nessa-cloud-gateway"
import { channelGateway } from "../workspace/adapters/gateway/channel-gateway"
import { CHANNEL_GATEWAY_ISSUE_SOURCES } from "../workspace/adapters/gateway/channel-gateway-defaults"
import { cachedLoad, lazyAsyncGateway, lazySubscription } from "./lazy-gateway"

function deferred<T>() {
  let resolve!: (value: T) => void
  let reject!: (reason?: unknown) => void
  const promise = new Promise<T>((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

describe("lazySubscription", () => {
  it("disposes immediately when unsubscribed before the lazy loader resolves", async () => {
    const gate = deferred<() => void>()
    const realUnsubscribe = vi.fn()
    const subscribe = lazySubscription((_listener: () => void) => gate.promise)

    const dispose = subscribe(() => {})
    expect(typeof dispose).toBe("function")

    dispose()
    expect(realUnsubscribe).not.toHaveBeenCalled()

    gate.resolve(realUnsubscribe)
    await Promise.resolve()
    await Promise.resolve()

    expect(realUnsubscribe).toHaveBeenCalledTimes(1)
  })

  it("calls the real disposer when unsubscribed after the lazy loader resolves", async () => {
    const gate = deferred<() => void>()
    const realUnsubscribe = vi.fn()
    const subscribe = lazySubscription((_listener: () => void) => gate.promise)

    const dispose = subscribe(() => {})
    gate.resolve(realUnsubscribe)
    await Promise.resolve()
    await Promise.resolve()

    expect(realUnsubscribe).not.toHaveBeenCalled()
    dispose()
    dispose()
    expect(realUnsubscribe).toHaveBeenCalledTimes(1)
  })
})

describe("lazyAsyncGateway", () => {
  it("exposes synchronous data properties and disposers without routing them through the async trap", async () => {
    interface SampleGateway {
      readonly pollMs: number
      readonly limits: { readonly max: number }
      follow(listener: (value: string) => void): () => void
      read(): Promise<string>
    }

    const realStop = vi.fn()
    const realFollow = vi.fn(() => realStop)
    const realRead = vi.fn(async () => "ok")
    const loader = vi.fn(async (): Promise<SampleGateway> => ({
      pollMs: 4_000,
      limits: { max: 5 },
      follow: realFollow,
      read: realRead,
    }))
    const load = cachedLoad(loader)
    const gateway = lazyAsyncGateway<SampleGateway>(load, {
      pollMs: 4_000,
      limits: { max: 5 },
      follow: lazySubscription((listener) => load().then((g) => g.follow(listener))),
    })

    expect(gateway.pollMs).toBe(4_000)
    expect(gateway.limits).toEqual({ max: 5 })
    expect(loader).not.toHaveBeenCalled()

    const stop = gateway.follow(() => {})
    expect(typeof stop).toBe("function")
    expect(await gateway.read()).toBe("ok")
    expect(loader).toHaveBeenCalledTimes(1)
    expect(realFollow).toHaveBeenCalledTimes(1)
    stop()
    expect(realStop).toHaveBeenCalledTimes(1)
  })

  it("retries loading after a failed load attempt", async () => {
    interface PingGateway {
      ping(): Promise<string>
    }
    const loader = vi
      .fn<() => Promise<PingGateway>>()
      .mockRejectedValueOnce(new Error("chunk failed"))
      .mockResolvedValueOnce({ ping: async () => "pong" })

    const gateway = lazyAsyncGateway<PingGateway>(loader)
    await expect(gateway.ping()).rejects.toThrow("chunk failed")
    expect(await gateway.ping()).toBe("pong")
    expect(loader).toHaveBeenCalledTimes(2)
  })
})

describe("single-owner gateway defaults", () => {
  it("matches adapter runtime properties with shared default constants", () => {
    const neverConnected = () => new Promise<never>(() => {})
    const noop = () => {}
    const after = () => noop

    const aws = awsSetupGateway({
      connected: neverConnected,
      timeZone: "UTC",
      openInBrowser: noop,
    })
    expect(aws.pollMs).toBe(AWS_SETUP_POLL_MS)
    expect(aws.signIn.pollMs).toBe(AWS_SIGN_IN_POLL_MS)
    expect(aws.signIn.openingPollMs).toBe(AWS_SIGN_IN_OPENING_POLL_MS)

    expect(boatGateway(neverConnected, noop).pollMs).toBe(BOAT_POLL_MS)
    expect(githubGateway({ connected: neverConnected }).pollMs).toBe(GITHUB_POLL_MS)
    expect(nessaCloudGateway(neverConnected, noop).pollMs).toBe(NESSA_CLOUD_POLL_MS)

    const linked = linkedDevicesGateway({
      connected: neverConnected,
      after,
      newId: () => "attempt",
    })
    expect(linked.pollMs).toBe(LINKED_DEVICES_POLL_MS)
    expect(linked.switchWaitMs).toBe(LINKED_DEVICES_SWITCH_WAIT_MS)

    const mcp = mcpServersGateway({ connected: neverConnected, after })
    expect(mcp.limits).toEqual(MCP_SERVERS_LIMITS)

    const channels = channelGateway({
      connected: neverConnected,
      agents: neverConnected,
    })
    expect(channels.issueSources).toBe(CHANNEL_GATEWAY_ISSUE_SOURCES)
  })
})
