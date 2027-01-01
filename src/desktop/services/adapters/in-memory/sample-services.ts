import type { ServicesSource } from "../../application/ports"
import { noServers, type FoundServers } from "../../model/found-server"
import type { Service } from "../../model/service"

export const sampleServicesList: readonly Service[] = [
  {
    serviceId: "api",
    name: "API",
    command: "pnpm dev:api",
    port: 4000,
    run: 1,
    state: "answering",
    leftOver: false,
    startedAtMs: 1,
  },
  {
    serviceId: "shop",
    name: "Shop",
    command: "pnpm dev",
    port: 3000,
    run: 2,
    state: "answering",
    leftOver: false,
    startedAtMs: 1,
  },
  {
    serviceId: "worker",
    name: "Worker",
    command: "pnpm worker --queue orders",
    run: 1,
    state: "running",
    leftOver: false,
    startedAtMs: 1,
  },
]

const sampleServicesOf: Readonly<Record<string, readonly Service[]>> = {
  "page-mode": [
    {
      serviceId: "page-shop",
      name: "Shop",
      command: "pnpm dev",
      port: 3100,
      run: 1,
      state: "failed",
      leftOver: false,
      startedAtMs: 1,
    },
  ],
}

export const sampleServiceLog = [
  "> shop@0.4.0 dev",
  "> next dev --port 3000",
  "",
  "  Next.js 16.1.0",
  "  - Local: http://localhost:3000",
  "",
  " Ready in 1.4s",
  " GET / 200 in 41ms",
  " GET /cart 200 in 18ms",
  " POST /api/orders 201 in 63ms",
].join("\n")

export const sampleFoundServers: FoundServers = {
  items: [
    { port: 5173, program: "node", folder: "apps/admin", onLocalhost: true },
    { port: 8025, program: "mailpit", onLocalhost: true },
  ],
  hasMore: false,
}

export function sampleServices(
  start: readonly Service[] = sampleServicesList,
  text: string = sampleServiceLog,
  found: Readonly<Record<string, FoundServers>> = {},
): ServicesSource {
  const changed = new Map(Object.entries(sampleServicesOf))
  const of = (sessionId: string) => changed.get(sessionId) ?? start
  return {
    list: async (sessionId) => ({ ok: true, value: of(sessionId) }),
    log: async (sessionId, serviceId) => ({
      ok: true,
      value: {
        run: of(sessionId).find((each) => each.serviceId === serviceId)?.run ?? 1,
        text,
        cut: false,
      },
    }),
    find: async (sessionId) => ({
      ok: true,
      value:
        (Object.hasOwn(found, sessionId) ? found[sessionId] : undefined) ?? noServers,
    }),
    act: async (sessionId, serviceId, act) => {
      const services = of(sessionId)
      changed.set(
        sessionId,
        act === "remove"
          ? services.filter((each) => each.serviceId !== serviceId)
          : services.map((each) =>
              each.serviceId !== serviceId
                ? each
                : act === "stop"
                  ? { ...each, state: "stopped" }
                  : {
                      ...each,
                      run: each.run + 1,
                      state:
                        each.state === "failed"
                          ? "failed"
                          : each.port === undefined
                            ? "running"
                            : "answering",
                    },
            ),
      )
      return { ok: true, value: undefined }
    },
  }
}
