import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { SIGNED_OUT_KEY } from "../src/gateway-env.ts"
import type { World } from "../src/index.ts"

export type ModelRequest = {
  readonly text: string
  readonly model: string | null
  readonly status: number | null
  readonly credential: string
  readonly body: {
    readonly tools?: readonly { readonly name: string }[]
    readonly messages?: readonly { readonly role: string; readonly content: unknown }[]
  } | null
}

export type ModelReply = {
  readonly text: string
  readonly tools?: readonly { readonly name: string; readonly input?: object }[]
}

type Provider = {
  readonly anthropicBaseUrl: string
  key(account: string, key: string): string
  seen(): readonly ModelRequest[]
  close(): Promise<void>
}

export async function withScriptedModel(
  world: World,
  reply: (request: ModelRequest) => ModelReply,
  run: (provider: Provider) => Promise<void>,
  whileStopped: () => void = () => undefined,
): Promise<void> {
  const { startFakeModelProvider } = (await import(
    new URL("./helpers/fake-model-provider.mjs", import.meta.url).href
  )) as {
    startFakeModelProvider(options: {
      readonly reply: (text: string, request: ModelRequest) => ModelReply
    }): Promise<Provider>
  }
  const provider = await startFakeModelProvider({ reply: (_, request) => reply(request) })
  provider.key("eval", SIGNED_OUT_KEY)
  const account = join(world.server.directory, "home", ".claude")
  try {
    await world.server.restart({
      whileStopped: () => {
        mkdirSync(account, { recursive: true })
        writeFileSync(
          join(account, "settings.json"),
          JSON.stringify({ env: { ANTHROPIC_BASE_URL: provider.anthropicBaseUrl } }),
        )
        whileStopped()
      },
    })
    await run(provider)
  } finally {
    await provider.close()
  }
}

export const isTurn = ({ body }: ModelRequest): boolean => (body?.tools?.length ?? 0) > 0

export function toolResults({ body }: ModelRequest): number {
  const messages = body?.messages ?? []
  const parts = messages.map(({ content }) =>
    Array.isArray(content) ? (content as readonly { readonly type?: string }[]) : [],
  )
  const asked = parts.findLastIndex(
    (each, at) =>
      messages[at]?.role === "user" && !each.some(({ type }) => type === "tool_result"),
  )
  return parts
    .slice(asked + 1)
    .flat()
    .filter(({ type }) => type === "tool_result").length
}
