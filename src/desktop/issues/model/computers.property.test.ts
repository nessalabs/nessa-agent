import { describe, expect, it } from "vitest"
import type { GatewaySnapshot } from "../../workspace/model/gateway-id"
import { channelOnGateway, homeGateway } from "../../workspace/model/project-join"
import {
  computersOf,
  parseComputerFilter,
  projectGroups,
  serializeComputerFilter,
  shownFilter,
  type ComputerFilter,
  type Placed,
} from "./computers"

const universe: readonly GatewaySnapshot[] = [
  {
    gatewayId: "local",
    label: "This Mac",
    url: "ws://127.0.0.1:1",
    isLocal: true,
    status: "connected",
    updatedAtMs: 0,
  },
  {
    gatewayId: "dev",
    label: "dev-desktop",
    url: "ws://127.0.0.1:2",
    isLocal: false,
    status: "connected",
    sshHost: { alias: "dev-desktop", registrationId: "r1" },
    updatedAtMs: 0,
  },
  {
    gatewayId: "gpu",
    label: "gpu-box",
    url: "ws://127.0.0.1:3",
    isLocal: false,
    status: "disconnected",
    updatedAtMs: 0,
  },
]

const channels: readonly (Placed & {
  readonly name: string
  readonly gatewayId?: string
})[] = [
  { id: "gateway-conversations", name: "Conversations" },
  { id: "p1", name: "nessa-agent" },
  { id: "gw:dev:gateway-conversations", name: "Conversations", gatewayId: "dev" },
  { id: "gw:dev:p2", name: "ml", gatewayId: "dev" },
  { id: "gw:gpu:gateway-conversations", name: "Conversations", gatewayId: "gpu" },
  { id: "gw:gone:p3", name: "left", gatewayId: "gone" },
  {
    id: "p4",
    name: "runs on the host",
    places: { home: "gw:dev:p4", on: { local: "p4", dev: "gw:dev:p4" } },
  },
  {
    id: "p5",
    name: "copied to the box",
    places: { home: "p5", on: { local: "p5", gpu: "gw:gpu:p5" } },
  },
]

function subsets<T>(items: readonly T[]): T[][] {
  return items.reduce<T[][]>(
    (all, item) => [...all, ...all.map((each) => [...each, item])],
    [[]],
  )
}

const choices: readonly ComputerFilter[] = [
  "all",
  { gatewayId: "local" },
  { gatewayId: "dev" },
  { gatewayId: "gpu" },
  { gatewayId: "gone" },
]

describe("computers", () => {
  for (const gateways of subsets(universe)) {
    for (const order of [gateways, [...gateways].reverse()]) {
      const computers = computersOf(order)
      const name = order.map((each) => each.gatewayId).join(",") || "none"

      it(`lists This Mac first and every gateway once (${name})`, () => {
        expect(computers.map((each) => each.gatewayId).sort()).toEqual(
          order.map((each) => each.gatewayId).sort(),
        )
        const local = computers.findIndex((each) => each.kind === "local")
        expect(local === -1 || local === 0).toBe(true)
        expect(computersOf([...order].reverse())).toEqual(computers)
      })

      for (const chosen of choices) {
        const filter = shownFilter(chosen, computers)
        const groups = projectGroups(channels, computers, filter)
        const label = chosen === "all" ? "all" : chosen.gatewayId

        it(`keeps a filter only on a listed computer among two or more (${name}, ${label})`, () => {
          if (filter === "all") return
          expect(computers.length).toBeGreaterThan(1)
          expect(computers.some((each) => each.gatewayId === filter.gatewayId)).toBe(true)
          expect(filter).toEqual(chosen)
        })

        it(`shows each project on the chosen computer once, under its home (${name}, ${label})`, () => {
          const listed = groups.flatMap((group) => group.channels)
          expect(new Set(listed.map((each) => each.id)).size).toBe(listed.length)
          const expected = channels.filter(
            (each) =>
              filter === "all" || channelOnGateway(each, filter.gatewayId) !== undefined,
          )
          expect(listed.map((each) => each.id).sort()).toEqual(
            expected.map((each) => each.id).sort(),
          )
          for (const group of groups)
            if (group.headed && group.computer)
              for (const channel of group.channels)
                expect(homeGateway(channel)).toBe(group.computer.gatewayId)
        })

        it(`carries the chosen computer on its one group (${name}, ${label})`, () => {
          if (filter === "all") return
          expect(groups).toHaveLength(1)
          expect(groups[0]?.computer?.gatewayId).toBe(filter.gatewayId)
        })

        it(`heads groups only when all of two or more computers show (${name}, ${label})`, () => {
          const headed = groups.filter((group) => group.headed)
          expect(headed.length > 0).toBe(filter === "all" && computers.length > 1)
          if (headed.length > 0) {
            expect(headed.map((group) => group.computer?.gatewayId)).toEqual(
              computers.map((each) => each.gatewayId),
            )
            expect(
              groups.filter((group) => !group.headed).every((group) => !group.computer),
            ).toBe(true)
          }
        })
      }
    }
  }

  it("reads back what it stores", () => {
    for (const chosen of choices)
      expect(parseComputerFilter(serializeComputerFilter(chosen))).toEqual(chosen)
    expect(parseComputerFilter(null)).toBe("all")
    expect(parseComputerFilter("")).toBe("all")
  })
})
