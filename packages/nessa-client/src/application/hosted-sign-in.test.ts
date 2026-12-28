import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import {
  HostedSignIn,
  HostedSignInError,
  discoverHostedSignIn,
  type HostedTokenStore,
  type HostedTokens,
  gatewayOrigin,
} from "./hosted-sign-in.js"

const GATEWAY = "http://127.0.0.1:7777"
let clock = 0
const now = () => clock
const ISSUER = "https://auth.example.test"

function jwt(exp: number): string {
  const part = (value: object) => btoa(JSON.stringify(value)).replace(/=+$/, "")
  return `${part({ alg: "ES256" })}.${part({ exp, sub: "user_1" })}.c2ln`
}

type Call = { url: string; init?: RequestInit }

function provider(
  options: {
    refusesRefresh?: boolean
    discovery?: number
    presented?: "id_token" | "access_token"
    gate?: Promise<void>
    codeGate?: Promise<void>
    refreshAnswer?: { status: number; body?: unknown; raw?: string }
  } = {},
) {
  const calls: Call[] = []
  let issued = 0
  const fetcher = async (url: string, init?: RequestInit) => {
    calls.push({ url, init })
    const json = (status: number, body: unknown) =>
      new Response(JSON.stringify(body), {
        status,
        headers: { "content-type": "application/json" },
      })
    if (url === `${GATEWAY}/.well-known/nessa-identity`) {
      if (options.discovery) return json(options.discovery, {})
      return json(200, {
        issuer: ISSUER,
        clientId: "client_1",
        audience: "acme",
        scopes: ["openid", "profile", "offline_access"],
        presentedToken: options.presented ?? "id_token",
        authorizeParameters: [
          { name: "organization_id", value: "org_acme" },
          { name: "redirect_uri", value: "https://evil.test/cb" },
          { name: "state", value: "fixed" },
        ],
      })
    }
    if (url === `${ISSUER}/.well-known/openid-configuration`)
      return json(200, {
        issuer: ISSUER,
        authorization_endpoint: `${ISSUER}/authorize`,
        token_endpoint: `${ISSUER}/token`,
      })
    if (url === `${ISSUER}/token`) {
      const form = new URLSearchParams(String(init?.body))
      if (form.get("grant_type") === "refresh_token") await options.gate
      if (form.get("grant_type") === "authorization_code") await options.codeGate
      if (form.get("grant_type") === "refresh_token" && options.refusesRefresh)
        return json(400, { error: "invalid_grant" })
      if (form.get("grant_type") === "refresh_token" && options.refreshAnswer)
        return new Response(
          options.refreshAnswer.raw ?? JSON.stringify(options.refreshAnswer.body),
          { status: options.refreshAnswer.status },
        )
      issued += 1
      return json(200, {
        id_token: jwt(5_000 + issued * 300),
        access_token: jwt(1_000 + issued * 300),
        refresh_token: `refresh_${issued}`,
      })
    }
    return json(404, {})
  }
  return { calls, fetcher }
}

describe("hosted sign-in", () => {
  it("is absent for a gateway that is not hosted", async () => {
    const { fetcher } = provider({ discovery: 404 })
    expect(await discoverHostedSignIn(GATEWAY, fetcher)).toBeUndefined()
    expect(
      await HostedSignIn.forGateway(GATEWAY, { fetch: fetcher, now }),
    ).toBeUndefined()
  })

  it("[ENTORG-033|test|proof-carries-the-nonce] proves one change without touching the held sign-in", async () => {
    const { calls, fetcher } = provider({ presented: "access_token" })
    const signIn = (await HostedSignIn.forGateway(GATEWAY, { fetch: fetcher, now }))!
    const held = { token: jwt(9_000), expiresAt: 9_000 }
    await signIn.hold(held)
    const back = "http://127.0.0.1:9999/callback"
    const { url, request } = await signIn.proofAuthorization(back, "intent-1")
    const query = new URL(url).searchParams
    expect(query.get("nonce")).toBe("intent-1")
    expect(query.get("scope")).toBe("openid")
    expect(query.get("code_challenge_method")).toBe("S256")
    await expect(signIn.proof(request, `${back}?state=other&code=c1`)).rejects.toThrow(
      expect.objectContaining({ code: "state_mismatch" }),
    )
    const token = await signIn.proof(request, `${back}?state=${request.state}&code=c1`)
    expect(token).toBe(jwt(5_300))
    const form = new URLSearchParams(String(calls.at(-1)?.init?.body))
    expect(form.get("code_verifier")).toBe(request.verifier)
    expect(await signIn.tokens()).toEqual(held)
  })

  it("signs in with PKCE and the provider's extra parameters, and checks state", async () => {
    const { calls, fetcher } = provider({ presented: "access_token" })
    const signIn = (await HostedSignIn.forGateway(`ws://127.0.0.1:7777/session`, {
      fetch: fetcher,
      now,
    }))!
    const pending = await signIn.begin("http://127.0.0.1:9999/callback")
    const url = new URL(pending.url)
    expect(url.origin + url.pathname).toBe(`${ISSUER}/authorize`)
    expect(url.searchParams.get("code_challenge_method")).toBe("S256")
    expect(url.searchParams.get("organization_id")).toBe("org_acme")
    expect(url.searchParams.getAll("redirect_uri")).toEqual([
      "http://127.0.0.1:9999/callback",
    ])
    expect(url.searchParams.get("state")).not.toBe("fixed")
    expect(url.searchParams.get("scope")).toBe("openid profile offline_access")
    await expect(
      pending.complete("http://127.0.0.1:9999/callback?code=c&state=wrong"),
    ).rejects.toMatchObject({ code: "state_mismatch" })
    const state = url.searchParams.get("state")!
    const tokens = await pending.complete(
      `http://127.0.0.1:9999/callback?code=c&state=${state}`,
    )
    expect(tokens.expiresAt).toBe(1_300)
    expect(await signIn.token()).toBe(jwt(1_300))
    const exchange = new URLSearchParams(String(calls.at(-1)?.init?.body))
    expect(exchange.get("code_verifier")).toBeTruthy()
    expect(exchange.get("client_id")).toBe("client_1")
  })

  it("refuses a provider whose discovery names another issuer", async () => {
    const { fetcher } = provider()
    const lying = async (url: string, init?: RequestInit) =>
      url.endsWith("/openid-configuration")
        ? new Response(JSON.stringify({ issuer: "https://evil.test" }), { status: 200 })
        : fetcher(url, init)
    const signIn = (await HostedSignIn.forGateway(GATEWAY, { fetch: lying, now }))!
    await expect(signIn.begin("http://127.0.0.1:1/cb")).rejects.toMatchObject({
      code: "provider_mismatch",
    })
  })

  it("hands its token only to a connection to its own gateway", async () => {
    const { fetcher } = provider()
    const signIn = (await HostedSignIn.forGateway(GATEWAY, { fetch: fetcher, now }))!
    await signIn.hold({
      token: jwt(600),
      expiresAt: 600,
    })
    const source = signIn.credentialSource()
    const context = { clientId: "c", stage: "ci" as const }
    expect(
      await source.load({ ...context, url: "ws://127.0.0.1:7777/session" }),
    ).toContain(".")
    await expect(
      source.load({ ...context, url: "ws://127.0.0.1:8888/session" }),
    ).rejects.toThrow(/another gateway/)
    expect(gatewayOrigin("wss://a.example/session")).toBe("https://a.example")
  })

  it("refreshes once for callers that ask together, and forgets a refused sign-in", async () => {
    const { calls, fetcher } = provider()
    const signIn = (await HostedSignIn.forGateway(GATEWAY, { fetch: fetcher, now }))!
    await signIn.hold({ token: jwt(100), refreshToken: "refresh_0", expiresAt: 100 })
    clock = 90_000
    const [a, b] = await Promise.all([signIn.token(), signIn.token()])
    expect(a).toBe(b)
    expect(calls.filter((each) => each.url === `${ISSUER}/token`)).toHaveLength(1)
    clock = 0
    expect(await signIn.token()).toBe(a)

    const refused = provider({ refusesRefresh: true })
    const ended = (await HostedSignIn.forGateway(GATEWAY, {
      fetch: refused.fetcher,
      now,
    }))!
    await ended.hold({ token: jwt(100), refreshToken: "r", expiresAt: 100 })
    clock = 90_000
    await expect(ended.token()).rejects.toBeInstanceOf(HostedSignInError)
    expect(await ended.tokens()).toBeUndefined()
  })

  it("makes of every provider answer in the shared table what the table says", async () => {
    const table = JSON.parse(
      readFileSync(
        new URL(
          "../../../../protocol/fixtures/hosted-token-answers.json",
          import.meta.url,
        ),
        "utf8",
      ),
    ) as {
      answers: Array<{
        name: string
        status: number
        body?: unknown
        raw?: string
        outcome: string
      }>
    }
    const codes: Record<string, string> = {
      refused: "refused",
      unreachable: "provider_unreachable",
      mismatch: "provider_mismatch",
    }
    for (const { name, status, body, raw, outcome } of table.answers) {
      const { fetcher } = provider({ refreshAnswer: { status, body, raw } })
      const signIn = (await HostedSignIn.forGateway(GATEWAY, { fetch: fetcher, now }))!
      const held = { token: jwt(100), refreshToken: "r", expiresAt: 100 }
      await signIn.hold(held)
      clock = 90_000
      await expect(signIn.refresh(), name).rejects.toMatchObject({ code: codes[outcome] })
      expect(await signIn.tokens(), name).toEqual(
        outcome === "refused" ? undefined : held,
      )
      await signIn.signOut()
      clock = 0
    }
  })

  it("keeps refreshing on its retry timer while the provider rate-limits it", async () => {
    const { fetcher } = provider({ refreshAnswer: { status: 429, body: {} } })
    const signIn = (await HostedSignIn.forGateway(GATEWAY, { fetch: fetcher, now }))!
    await signIn.hold({ token: jwt(1_000), refreshToken: "r", expiresAt: 1_000 })
    const timers: Array<() => void> = []
    const ended: unknown[] = []
    clock = 900_000
    const stop = signIn.keepFresh(
      { refresh: async () => {} },
      {
        setTimer: (_ms, run) => {
          timers.push(run)
          return () => {}
        },
        onSignedOut: (error) => void ended.push(error),
      },
    )
    await new Promise((done) => setTimeout(done, 0))
    timers[0]!()
    await new Promise((done) => setTimeout(done, 0))
    expect(ended).toEqual([])
    expect(timers).toHaveLength(2)
    expect(await signIn.tokens()).toBeDefined()
    stop()
    await signIn.signOut()
    clock = 0
  })

  it("never brings back tokens a sign-out forgot while a refresh was out", async () => {
    let release = () => {}
    const gate = new Promise<void>((done) => {
      release = done
    })
    const { fetcher } = provider({ gate })
    const signIn = (await HostedSignIn.forGateway(GATEWAY, { fetch: fetcher, now }))!
    await signIn.hold({ token: jwt(100), refreshToken: "r", expiresAt: 100 })
    const refreshed = signIn.refresh()
    await new Promise((done) => setTimeout(done, 0))
    const signedOut = signIn.signOut()
    release()
    await refreshed
    await signedOut
    expect(await signIn.tokens()).toBeUndefined()
  })

  it("never holds a code exchange's answer after a sign-out or a newer sign-in replaced it", async () => {
    for (const replace of ["sign-out", "newer sign-in"] as const) {
      let release = () => {}
      const codeGate = new Promise<void>((done) => {
        release = done
      })
      const { fetcher } = provider({ codeGate })
      const signIn = (await HostedSignIn.forGateway(GATEWAY, { fetch: fetcher, now }))!
      const pending = await signIn.begin("http://127.0.0.1:9999/callback")
      const state = new URL(pending.url).searchParams.get("state")!
      const late = pending.complete(
        `http://127.0.0.1:9999/callback?code=c&state=${state}`,
      )
      await new Promise((done) => setTimeout(done, 0))
      const newer = { token: jwt(900), refreshToken: "refresh_newer", expiresAt: 900 }
      if (replace === "sign-out") await signIn.signOut()
      else await signIn.hold(newer)
      release()
      await expect(late, replace).rejects.toMatchObject({ code: "superseded" })
      expect(await signIn.tokens(), replace).toEqual(
        replace === "sign-out" ? undefined : newer,
      )
      await signIn.signOut()
    }
  })

  it("lets sign-ins kept in different places finish together, and makes one place one slot", async () => {
    const started = async (signIn: HostedSignIn) => {
      const pending = await signIn.begin("http://127.0.0.1:9999/callback")
      const state = new URL(pending.url).searchParams.get("state")!
      return () =>
        pending.complete(`http://127.0.0.1:9999/callback?code=c&state=${state}`)
    }
    let release = () => {}
    const codeGate = new Promise<void>((done) => {
      release = done
    })
    const { fetcher } = provider({ codeGate })
    const people = await Promise.all(
      [1, 2, 3].map(
        async () => (await HostedSignIn.forGateway(GATEWAY, { fetch: fetcher, now }))!,
      ),
    )
    const exchanges = (await Promise.all(people.map(started))).map((complete) =>
      complete(),
    )
    await new Promise((done) => setTimeout(done, 0))
    release()
    const held = await Promise.all(exchanges)
    for (const [index, signIn] of people.entries())
      expect(await signIn.tokens()).toEqual(held[index])

    const place = {}
    const kept = new Map<string, HostedTokens>()
    const store = (): HostedTokenStore => ({
      place,
      load: async (key) => kept.get(key),
      save: async (key, tokens) =>
        void (tokens ? kept.set(key, tokens) : kept.delete(key)),
    })
    let releaseShared = () => {}
    const sharedGate = new Promise<void>((done) => {
      releaseShared = done
    })
    const shared = provider({ codeGate: sharedGate })
    const first = (await HostedSignIn.forGateway(GATEWAY, {
      fetch: shared.fetcher,
      now,
      store: store(),
    }))!
    const second = (await HostedSignIn.forGateway(GATEWAY, {
      fetch: shared.fetcher,
      now,
      store: store(),
    }))!
    const late = (await started(first))()
    await new Promise((done) => setTimeout(done, 0))
    await second.signOut()
    releaseShared()
    await expect(late).rejects.toMatchObject({ code: "superseded" })
    expect(await first.tokens()).toBeUndefined()
  })

  it("keeps a session fresh: refresh at the provider, then connection.refresh", async () => {
    const { fetcher } = provider()
    const signIn = (await HostedSignIn.forGateway(GATEWAY, { fetch: fetcher, now }))!
    await signIn.hold({ token: jwt(1_000), refreshToken: "r", expiresAt: 1_000 })
    const timers: Array<{ ms: number; run: () => void }> = []
    const sent: string[] = []
    clock = 900_000
    const stop = signIn.keepFresh(
      { refresh: async ({ identityToken }) => void sent.push(identityToken) },
      {
        setTimer: (ms, run) => {
          timers.push({ ms, run })
          return () => {}
        },
      },
    )
    await new Promise((done) => setTimeout(done, 0))
    expect(timers[0]?.ms).toBe(40_000)
    timers[0]!.run()
    await new Promise((done) => setTimeout(done, 0))
    await new Promise((done) => setTimeout(done, 0))
    expect(sent).toEqual([(await signIn.tokens())!.token])
    expect(timers).toHaveLength(2)
    stop()
  })

  it("uses a token with no refresh token until it expires, then says signed out", async () => {
    const { fetcher } = provider()
    const signIn = (await HostedSignIn.forGateway(GATEWAY, { fetch: fetcher, now }))!
    await signIn.hold({ token: jwt(1_000), expiresAt: 1_000 })
    const timers: Array<{ ms: number; run: () => void }> = []
    const ended: Error[] = []
    const sent: string[] = []
    clock = 900_000
    const stop = signIn.keepFresh(
      { refresh: async ({ identityToken }) => void sent.push(identityToken) },
      {
        setTimer: (ms, run) => {
          timers.push({ ms, run })
          return () => {}
        },
        onSignedOut: (error) => void ended.push(error),
      },
    )
    await new Promise((done) => setTimeout(done, 0))
    expect(timers.map((timer) => timer.ms)).toEqual([100_000])
    clock = 999_000
    expect(await signIn.token()).toBe(jwt(1_000))
    expect(ended).toEqual([])
    clock = 1_000_000
    await expect(signIn.token()).rejects.toMatchObject({ code: "signed_out" })
    await expect(
      signIn.credentialSource().load({ url: `${GATEWAY}/product` } as never),
    ).rejects.toThrow("sign in to this organization again")
    timers[0]!.run()
    await new Promise((done) => setTimeout(done, 0))
    expect(ended).toHaveLength(1)
    expect(ended[0]).toMatchObject({ code: "signed_out" })
    expect(sent).toEqual([])
    expect(timers).toHaveLength(1)
    stop()
    await signIn.signOut()
    clock = 0
  })

  it("makes of every redirect-refusal answer in the shared table what the table says", async () => {
    const table = JSON.parse(
      readFileSync(
        new URL(
          "../../../../protocol/fixtures/hosted-redirect-refusals.json",
          import.meta.url,
        ),
        "utf8",
      ),
    ) as {
      message: string
      callback: Array<{
        name: string
        error?: string
        errorDescription?: string
        outcome: string
      }>
      token: Array<{
        name: string
        status: number
        body?: unknown
        raw?: string
        outcome: string
      }>
      authorize: Array<{
        name: string
        status: number
        location?: string
        contentType?: string
        raw?: string
        redirectRefused: boolean
      }>
    }

    const base = provider()
    const signIn = (await HostedSignIn.forGateway(GATEWAY, {
      fetch: base.fetcher,
      now,
    }))!
    for (const row of table.callback) {
      const pending = await signIn.begin("http://127.0.0.1:27420/callback")
      const state = new URL(pending.url).searchParams.get("state")!
      const back = new URL("http://127.0.0.1:27420/callback")
      back.searchParams.set("state", state)
      if (row.error !== undefined) back.searchParams.set("error", row.error)
      if (row.errorDescription !== undefined)
        back.searchParams.set("error_description", row.errorDescription)
      await expect(pending.complete(back.href), row.name).rejects.toMatchObject({
        code: row.outcome,
        ...(row.outcome === "redirect_refused" ? { message: table.message } : {}),
      })
    }

    const tokenCodes: Record<string, string> = {
      redirect_refused: "redirect_refused",
      refused: "refused",
      unreachable: "provider_unreachable",
      mismatch: "provider_mismatch",
    }
    for (const row of table.token) {
      const tokenFetcher = async (url: string, init?: RequestInit) => {
        if (url === `${ISSUER}/token`)
          return new Response(row.raw ?? JSON.stringify(row.body), {
            status: row.status,
            headers: { "content-type": "application/json" },
          })
        return base.fetcher(url, init)
      }
      const tokenSignIn = (await HostedSignIn.forGateway(GATEWAY, {
        fetch: tokenFetcher,
        now,
      }))!
      const pending = await tokenSignIn.begin("http://127.0.0.1:27420/callback")
      const state = new URL(pending.url).searchParams.get("state")!
      await expect(
        pending.complete(`http://127.0.0.1:27420/callback?code=c&state=${state}`),
        row.name,
      ).rejects.toMatchObject({
        code: tokenCodes[row.outcome],
        ...(row.outcome === "redirect_refused" ? { message: table.message } : {}),
      })
    }

    for (const row of table.authorize) {
      const probeFetcher = async (url: string, init?: RequestInit) => {
        if (url.startsWith(`${ISSUER}/authorize`)) {
          const headers: Record<string, string> = {}
          if (row.location !== undefined) headers.location = row.location
          if (row.contentType !== undefined) headers["content-type"] = row.contentType
          return new Response(row.raw ?? "", { status: row.status, headers })
        }
        return base.fetcher(url, init)
      }
      const fetchSignIn = (await HostedSignIn.forGateway(GATEWAY, {
        fetch: probeFetcher,
        now,
      }))!
      if (row.redirectRefused) {
        await expect(
          fetchSignIn.verifyRedirect("http://127.0.0.1:54321/callback"),
          `fetch: ${row.name}`,
        ).rejects.toMatchObject({
          code: "redirect_refused",
          message: table.message,
        })
        await expect(
          signIn.verifyRedirect("http://127.0.0.1:54321/callback", {
            probe: async () => ({
              status: row.status,
              location: row.location ?? null,
              contentType: row.contentType ?? null,
              body: row.raw ?? null,
            }),
          }),
          `host probe: ${row.name}`,
        ).rejects.toMatchObject({
          code: "redirect_refused",
          message: table.message,
        })
      } else {
        await expect(
          fetchSignIn.verifyRedirect("http://127.0.0.1:27420/callback"),
          `fetch: ${row.name}`,
        ).resolves.toBeUndefined()
        await expect(
          signIn.verifyRedirect("http://127.0.0.1:27420/callback", {
            probe: async () => ({
              status: row.status,
              location: row.location ?? null,
              contentType: row.contentType ?? null,
              body: row.raw ?? null,
            }),
          }),
          `host probe: ${row.name}`,
        ).resolves.toBeUndefined()
      }
    }
  })

  it("uses a fresh disposable state for verifyRedirect and tolerates CORS failures", async () => {
    const base = provider()
    const seenStates: string[] = []
    const signIn = (await HostedSignIn.forGateway(GATEWAY, {
      fetch: async (url, init) => {
        if (url.startsWith(`${ISSUER}/authorize`)) throw new TypeError("Failed to fetch")
        return base.fetcher(url, init)
      },
      now,
    }))!
    await expect(
      signIn.verifyRedirect("http://127.0.0.1:27420/callback"),
    ).resolves.toBeUndefined()

    await signIn.verifyRedirect("http://127.0.0.1:27420/callback", {
      probe: async (url) => {
        seenStates.push(new URL(url).searchParams.get("state")!)
        return { status: 200, location: null, contentType: "text/html", body: null }
      },
    })
    const live = await signIn.authorization("http://127.0.0.1:27420/callback")
    expect(seenStates).toHaveLength(1)
    expect(seenStates[0]).not.toBe(live.request.state)

    const failingBody = new ReadableStream<Uint8Array>({
      start(controller) {
        controller.enqueue(new TextEncoder().encode('{"error":"invalid_request"'))
        controller.error(new TypeError("network reset"))
      },
    })
    const stalling = (await HostedSignIn.forGateway(GATEWAY, {
      fetch: async (url, init) => {
        if (url.startsWith(`${ISSUER}/authorize`))
          return new Response(failingBody, {
            status: 400,
            headers: { "content-type": "application/json" },
          })
        return base.fetcher(url, init)
      },
      now,
    }))!
    await expect(
      stalling.verifyRedirect("http://127.0.0.1:27420/callback"),
    ).resolves.toBeUndefined()
  })
})
