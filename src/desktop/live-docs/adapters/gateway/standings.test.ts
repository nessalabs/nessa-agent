import { expect, it } from "vitest"
import { gatewayStandings } from "./standings"

interface Listed {
  gatewayId: string
  sshHost?: object
}

function world(list: Listed[], registered?: string[]) {
  const listeners = new Set<(list: readonly Listed[]) => void>()
  let heard = 0
  let now = registered
  let tell = () => {}
  const standings = gatewayStandings({
    local: "local",
    registry: {
      list: () => list,
      subscribe: (listener) => {
        listeners.add(listener)
        listener(list)
        return () => listeners.delete(listener)
      },
    },
    sshHosts: {
      registered: () => now,
      subscribe: (listener) => {
        tell = listener
        return () => {}
      },
    },
  })
  standings.onStandings(() => (heard += 1))
  return {
    ...standings,
    heard: () => heard,
    become: (next: Listed[]) => {
      list = next
      listeners.forEach((listener) => listener(list))
    },
    read: (hosts: string[]) => {
      now = hosts
      tell()
    },
  }
}

const lab = { gatewayId: "lab", sshHost: {} }
const work = { gatewayId: "work" }

it("[DOCAWAY-004|test|gateway-removed] knows a gateway as gone once a person removed it, and as here when it is back", () => {
  const { standing, become, heard } = world([work])
  expect([standing("work"), standing("local")]).toEqual(["here", "here"])
  const before = heard()
  become([])
  expect(heard()).toBe(before + 1)
  expect(standing("work")).toBe("gone")
  become([work])
  expect(standing("work")).toBe("here")
})

it("[DOCAWAY-004|test|removed-while-closed] can't tell about a missing gateway before the SSH hosts were read", () => {
  const { standing, read, heard } = world([work])
  expect(standing("lab")).toBe("unknown")
  const before = heard()
  read(["lab"])
  expect(heard()).toBe(before + 1)
  expect(standing("lab")).toBe("unknown")
  read([])
  expect(standing("lab")).toBe("gone")
})

it("[DOCAWAY-004|test|briefly-missing] does not take an SSH host for gone while it is still registered", () => {
  const { standing, become, read } = world([lab], ["lab"])
  become([])
  expect(standing("lab")).toBe("unknown")
  become([lab])
  expect(standing("lab")).toBe("here")
  become([])
  read([])
  expect(standing("lab")).toBe("gone")
})
