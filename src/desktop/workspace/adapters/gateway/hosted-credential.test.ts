import { describe, expect, it } from "vitest"
import type { connectWindow } from "@nessa/client/internal"
import { connectHosted } from "./hosted-connect"
import { hostedCredential, hostedTokensOf } from "./hosted-credential"

const GATEWAY = "wss://team.example.com/"
const ISSUER = "https://idp.example.com"

function jwt(exp: number): string {
  const part = (value: object) => btoa(JSON.stringify(value)).replace(/=+$/, "")
  return `${part({ alg: "ES256" })}.${part({ exp, iat: exp - 600 })}.c2ln`
}

function rotatingProvider(gate: Promise<void>) {
  let current = 1
  const spent: string[] = []
  const json = (status: number, body: unknown) =>
    new Response(JSON.stringify(body), { status })
  const fetch = async (url: string, init?: RequestInit) => {
    if (url === "https://team.example.com/.well-known/nessa-identity")
      return json(200, {
        issuer: ISSUER,
        clientId: "client",
        audience: "team",
        scopes: ["openid"],
        presentedToken: "id_token",
      })
    if (url === `${ISSUER}/.well-known/openid-configuration`)
      return json(200, {
        issuer: ISSUER,
        authorization_endpoint: `${ISSUER}/authorize`,
        token_endpoint: `${ISSUER}/token`,
      })
    const presented = new URLSearchParams(String(init?.body)).get("refresh_token") ?? ""
    spent.push(presented)
    await gate
    if (presented !== `r${current}`) return json(400, { error: "invalid_grant" })
    current += 1
    return json(200, { id_token: jwt(10_000 + current), refresh_token: `r${current}` })
  }
  return { fetch, spent }
}

describe("a hosted gateway's tokens across reconnects", () => {
  it("a reconnect waits for the refresh the last connection has out and uses what it wrote", async () => {
    let release = () => {}
    const gate = new Promise<void>((done) => {
      release = done
    })
    const provider = rotatingProvider(gate)
    let saved: string | null = hostedCredential({
      token: jwt(1_000),
      refreshToken: "r1",
      expiresAt: 1_000,
      issuedAt: 400,
    })
    const connection = () =>
      connectHosted(
        {
          url: GATEWAY,
          role: "surface",
          surface: { kind: "desktop", instance: "test" },
          client: { id: "test", version: "0", platform: "browser" },
        },
        {
          now: () => 990_000,
          load: () => saved ?? undefined,
          save: (next) => {
            saved = next
          },
          fetch: provider.fetch,
          connect: (async (options: {
            credentialSource: { load(context: { url: string }): Promise<string> }
          }) => {
            await options.credentialSource.load({ url: GATEWAY })
            return { connection: { refresh: async () => {} }, onClose: () => () => {} }
          }) as unknown as typeof connectWindow,
        },
      )
    const closing = connection()
    await new Promise((done) => setTimeout(done, 0))
    const reconnect = connection()
    await new Promise((done) => setTimeout(done, 0))
    release()
    await closing
    await reconnect
    expect(provider.spent).toEqual(["r1"])
    expect(hostedTokensOf(saved ?? "")?.refreshToken).toBe("r2")
  })
})
