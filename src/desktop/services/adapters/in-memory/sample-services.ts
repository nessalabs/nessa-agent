import type { ServicesSource } from "../../application/ports"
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

export function sampleServices(
  start: readonly Service[] = sampleServicesList,
  text: string = sampleServiceLog,
): ServicesSource {
  let services = start
  return {
    list: async () => ({ ok: true, value: services }),
    log: async (_, serviceId) => ({
      ok: true,
      value: {
        run: services.find((each) => each.serviceId === serviceId)?.run ?? 1,
        text,
        cut: false,
      },
    }),
    act: async (_, serviceId, act) => {
      services =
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
                      state: each.port === undefined ? "running" : "answering",
                    },
            )
      return { ok: true, value: undefined }
    },
  }
}
