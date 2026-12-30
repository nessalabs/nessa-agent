import type {
  ScreenAction,
  ScreenAsk,
  ScreenEnded,
  WindowAnswerScreenParams,
} from "@nessa/client/internal"

type Answer = Omit<WindowAnswerScreenParams, "commandId">

export interface ScreenHost {
  begin(ask: number, turn: string): Promise<void>
  over(turn: string): Promise<void>
  read(turn: string): Promise<Answer>
  type(
    turn: string,
    words: { text: string; reading: number; replace?: string },
  ): Promise<Answer>
}

export interface ScreenClient {
  readonly window: { answerScreen(params: WindowAnswerScreenParams): Promise<unknown> }
  on(event: "window.screenAsked", handler: (ask: ScreenAsk) => void): () => void
  on(event: "window.screenEnded", handler: (ended: ScreenEnded) => void): () => void
}

export interface ScreenSession {
  get(): ScreenClient | null
  subscribe(listener: () => void): () => void
}

export type AskedPlace = ReturnType<typeof askedPlace>

export function askedPlace(session: ScreenSession, host: ScreenHost) {
  const turns = new Set<string>()
  let unfollow = () => {}

  async function over(turn: string): Promise<void> {
    if (!turns.delete(turn)) return
    await host
      .over(turn)
      .catch((error: unknown) => console.warn("Ask: a turn was not ended", error))
  }

  async function answered(turn: string, action: ScreenAction): Promise<Answer> {
    const { kind, text, reading, replace } = action
    if (!turns.has(turn)) return { outcome: "refused", code: "over" }
    if (kind === "read")
      return host.read(turn).catch((error: unknown) => {
        console.warn("Ask: the field could not be read", error)
        return { outcome: "refused", code: "app_silent" }
      })
    if (text === undefined || reading === undefined)
      return { outcome: "refused", code: "read_first" }
    const words = { text, reading, ...(replace === undefined ? {} : { replace }) }
    return host.type(turn, words).catch((error: unknown) => {
      console.warn("Ask: whether the words were typed is not known", error)
      return { outcome: "unsure" }
    })
  }

  function follow(): void {
    unfollow()
    for (const turn of [...turns]) void over(turn)
    const client = session.get()
    if (!client) {
      unfollow = () => {}
      return
    }
    const asked = client.on(
      "window.screenAsked",
      ({ commandId, executionId, action }) => {
        void answered(executionId, action)
          .then((answer) => client.window.answerScreen({ commandId, ...answer }))
          .catch((error: unknown) =>
            console.warn("Ask: the agent was not told about the field", error),
          )
      },
    )
    const ended = client.on(
      "window.screenEnded",
      ({ executionId }) => void over(executionId),
    )
    unfollow = () => {
      asked()
      ended()
    }
  }

  follow()
  const unsubscribe = session.subscribe(follow)
  return {
    async begin(ask: number, turn: string): Promise<void> {
      turns.add(turn)
      await host.begin(ask, turn).catch((error: unknown) => {
        console.warn("Ask: the field of an ask could not be kept", error)
      })
    },
    over,
    stop() {
      unsubscribe()
      unfollow()
    },
  }
}
