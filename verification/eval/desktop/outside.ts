import { mkdirSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import { SERVICES, startOutside, type Service } from "../outside/world.ts"
import { waitFor, type PersonClient } from "../src/index.ts"

async function freePorts(count: number): Promise<readonly number[]> {
  const servers = Array.from({ length: count }, () => createServer())
  const listening = servers.map(
    (server) => new Promise<void>((done) => server.listen(0, "127.0.0.1", done)),
  )
  await Promise.all(listening)
  const ports = servers.map((server) => (server.address() as AddressInfo).port)
  await Promise.all(servers.map((server) => new Promise((done) => server.close(done))))
  return ports
}

export type StoryOutside = Awaited<ReturnType<typeof outsideFor>>

export async function outsideFor(
  directory: string,
  now: () => number,
  realAgents = true,
) {
  const [control, ...ports] = await freePorts(SERVICES.length + 1)
  const each = <T>(value: (port: number) => T) =>
    Object.fromEntries(SERVICES.map((id, at) => [id, value(ports[at])])) as Record<
      Service,
      T
    >
  const addresses = each((port) => `http://127.0.0.1:${port}`)
  const folder = join(directory, "outside")
  const settings = join(directory, "outside-settings.json")
  mkdirSync(folder, { recursive: true, mode: 0o700 })
  const outside = await startOutside(
    {
      folder,
      settings,
      gatewayData: folder,
      realAgents,
      website: "http://127.0.0.1:1",
      control,
      ports: each((port) => port),
      addresses,
    },
    now,
  )
  const at = `http://127.0.0.1:${control}`
  const machines = async () => {
    const state = await (await fetch(`${at}/state`)).json()
    return (state as { machines: readonly { id: string; state: string }[] }).machines
  }
  return {
    ...outside,
    addressOf: (service: Service) => addresses[service],
    machines,
    settings: async (value: object) => {
      writeFileSync(settings, JSON.stringify(value))
      await machines()
    },
    stopMachine: (id: string) =>
      fetch(`${at}/do`, {
        method: "POST",
        body: JSON.stringify({ do: "stop-machine", id }),
      }),
  }
}

export async function connectBoat(
  { machines }: Pick<PersonClient, "machines">,
  abort: AbortSignal,
): Promise<void> {
  await machines.signInBoat()
  const signIn = await waitFor(
    async () => (await machines.getBoatStatus()).signIn?.url,
    (url) => typeof url === "string",
    abort,
    "the page of the Boat sign-in",
  )
  await fetch(signIn ?? "")
  await waitFor(
    () => machines.getBoatStatus(),
    ({ state }) => state === "connected",
    abort,
    "Boat to be connected",
  )
}
