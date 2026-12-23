import type { AgentDescription, AgentsDescribeResult } from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import compiled from "../../../../protocol/defaults/agents-described.json"
import { windowAgents, type DescribedStamp } from "../../../onboarding/model/onboarding"
import { describedAgentsByGateway, type DescribingGateways } from "./described-agents"

const flush = async () => {
  for (let turn = 0; turn < 6; turn++) await Promise.resolve()
}

const answer = (gatewayEpoch: string, snapshotId: number, name: string) =>
  ({
    gatewayEpoch,
    snapshotId,
    agents: [{ ...(compiled.agents[0] as AgentDescription), name, displayName: name }],
  }) satisfies AgentsDescribeResult

function mount(read: () => Promise<AgentsDescribeResult>) {
  const listings = new Set<(stamp: DescribedStamp) => void>()
  return {
    list: (stamp: DescribedStamp) => {
      for (const listener of listings) listener(stamp)
    },
    source: {
      followClient(listener: (client: object) => void) {
        listener({ calls: { agents: { listDetails: read } } })
        return () => undefined
      },
      followListings(listener: (stamp: DescribedStamp) => void) {
        listings.add(listener)
        return () => {
          listings.delete(listener)
        }
      },
    },
  }
}

function gateways() {
  const watchers = new Set<() => void>()
  let mounted: ReturnType<typeof mount> | undefined
  const registry: DescribingGateways = {
    entry: () => mounted,
    onTopologyChange(listener) {
      watchers.add(listener)
      return () => watchers.delete(listener)
    },
    followSource(_id, attach) {
      let stop = mounted ? attach(mounted.source) : () => undefined
      const follow = () => {
        stop()
        stop = mounted ? attach(mounted.source) : () => undefined
      }
      watchers.add(follow)
      return () => {
        watchers.delete(follow)
        stop()
      }
    },
  }
  return {
    registry,
    put(next: ReturnType<typeof mount> | undefined) {
      mounted = next
      for (const watcher of [...watchers]) watcher()
    },
  }
}

describe("each environment's own agents", () => {
  it("asks again after a failed read, and never touches this Mac's list", async () => {
    const waiting: (() => void)[] = []
    const world = gateways()
    const read = vi
      .fn<() => Promise<AgentsDescribeResult>>()
      .mockRejectedValueOnce(new Error("reconnecting"))
      .mockResolvedValue(answer("box", 1, "quokka"))
    world.put(mount(read))
    const here = windowAgents.choices()
    const agents = describedAgentsByGateway(world.registry, (_ms, run) => {
      waiting.push(run)
      return () => undefined
    })("box")
    await flush()
    expect(agents.choices()).toEqual([])
    waiting.shift()?.()
    await flush()
    expect(agents.choices().map((each) => each.id)).toEqual(["quokka"])
    expect(windowAgents.choices()).toBe(here)
  })

  it("reads again for a newer listing and for a new connection, and starts over once removed", async () => {
    const world = gateways()
    let now = answer("box", 1, "one")
    const first = mount(async () => now)
    world.put(first)
    const of = describedAgentsByGateway(world.registry, () => () => undefined)
    const agents = of("box")
    await flush()
    now = answer("box", 2, "two")
    first.list({ gatewayEpoch: "box", snapshotId: 2 })
    await flush()
    expect(agents.choices().map((each) => each.id)).toEqual(["two"])
    now = answer("restarted", 1, "three")
    world.put(mount(async () => now))
    await flush()
    expect(agents.choices().map((each) => each.id)).toEqual(["three"])
    expect(of("box")).toBe(agents)
    world.put(undefined)
    expect(of("box")).not.toBe(agents)
  })
})
