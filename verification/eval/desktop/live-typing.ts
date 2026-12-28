import type { openSocket } from "./socket.ts"

type Socket = Awaited<ReturnType<typeof openSocket>>

const utf8 = new TextEncoder()
const STRING = 4
const AFTER = 0x80

function number(value: number): number[] {
  const bytes: number[] = []
  let rest = value
  while (rest > 127) {
    bytes.push((rest % 128) + 128)
    rest = Math.floor(rest / 128)
  }
  return [...bytes, rest]
}

function words(value: string): number[] {
  const bytes = utf8.encode(value)
  return [...number(bytes.length), ...bytes]
}

function typing(writer: number, typed: number, text: string): string {
  const place =
    typed === 0
      ? [STRING, 1, ...words("markdown")]
      : [STRING | AFTER, ...number(writer), ...number(typed - 1)]
  const update = [1, 1, ...number(writer), ...number(typed), ...place, ...words(text), 0]
  return Buffer.from(update).toString("base64")
}

export async function openToType(socket: Socket, artifactId: string) {
  const joined = await socket.request("docs.join", { artifactId })
  const { liveId, writerId, parts } = joined as {
    liveId: string
    writerId: number
    parts: number
  }
  for (let part = 0; part < parts; part += 1) {
    await socket.request("docs.getPart", { liveId, part })
  }
  let typed = 0
  const told = (event: string) =>
    socket.events
      .filter((each) => each.event === event)
      .map((each) => each.payload as { liveId: string; by?: { kind: string } })
      .filter((payload) => payload.liveId === liveId)
  return {
    type: async (text: string) => {
      const data = typing(writerId, typed, text)
      typed += text.length
      await socket.request("docs.change", { liveId, data, piece: 0 })
    },
    done: async () =>
      (await socket.request("docs.saveVersion", { liveId })).version as number,
    changedBy: (kind: "agent" | "person") =>
      told("docs.changed").filter((payload) => payload.by?.kind === kind).length,
    ended: () => told("docs.followEnded").length > 0,
  }
}
