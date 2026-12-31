import { waitFor } from "../../src/index.ts"

const ANSWER_MS = 5_000

type Said = {
  readonly id?: number
  readonly method?: string
  readonly params?: {
    readonly message?: string
    readonly targetInfo?: { targetId: string }
  }
  readonly result?: {
    readonly result?: { readonly value?: unknown }
    wasThrown?: boolean
  }
}

export type InspectedPage = {
  read<T>(expression: string): Promise<T>
  until<T>(expression: string, holds: (value: T) => boolean, what: string): Promise<T>
  close(): void
}

export async function inspectPage(
  origin: string,
  url: string,
  abort: AbortSignal,
): Promise<InspectedPage> {
  const listed = async () => {
    const answer = await fetch(origin, { signal: abort }).catch(() => undefined)
    const rows = (await answer?.text())?.split("</tr>") ?? []
    return rows
      .find((row) => row.includes(`class="targeturl">${url}<`))
      ?.match(/'(\/socket\/[^']+)'/)?.[1]
  }
  const address = await waitFor(
    listed,
    (found) => found !== undefined,
    abort,
    `the inspector to list ${url}`,
  )
  const socket = new WebSocket(new URL(address ?? "", origin.replace("http", "ws")))
  const waiting = new Map<number, (said: Said) => void>()
  let asked = 0
  let target: string | undefined
  socket.addEventListener("message", ({ data }) => {
    const said = JSON.parse(String(data)) as Said
    if (said.method === "Target.targetCreated") target = said.params?.targetInfo?.targetId
    if (said.method !== "Target.dispatchMessageFromTarget") return
    const inner = JSON.parse(said.params?.message ?? "{}") as Said
    if (inner.id !== undefined) waiting.get(inner.id)?.(inner)
  })
  const read = async <T>(expression: string): Promise<T> => {
    await waitFor(
      () => target,
      (known) => known !== undefined,
      abort,
      "the inspected page to say what it is",
    )
    const id = ++asked
    const answer = new Promise<Said>((resolve, reject) => {
      const late = setTimeout(
        () => reject(new Error("the page did not answer")),
        ANSWER_MS,
      )
      waiting.set(id, (said) => {
        clearTimeout(late)
        resolve(said)
      })
    })
    const message = JSON.stringify({
      id,
      method: "Runtime.evaluate",
      params: { expression, returnByValue: true },
    })
    socket.send(
      JSON.stringify({
        id: ++asked,
        method: "Target.sendMessageToTarget",
        params: { targetId: target, message },
      }),
    )
    const said = await answer.finally(() => waiting.delete(id))
    if (said.result?.wasThrown)
      throw new Error(`the page refused ${expression}: ${JSON.stringify(said.result)}`)
    return said.result?.result?.value as T
  }
  return {
    read,
    until: <T>(expression: string, holds: (value: T) => boolean, what: string) =>
      waitFor(() => read<T>(expression), holds, abort, what),
    close: () => socket.close(),
  }
}
