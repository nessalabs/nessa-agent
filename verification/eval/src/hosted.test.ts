import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { describe, test } from "node:test"
import {
  HOSTED_OIDC_API_KEY,
  HOSTED_OIDC_CLIENT,
  HOSTED_OIDC_ORGANIZATION,
  startHostedOidc,
} from "./hosted-oidc.ts"
import {
  hosted,
  HOSTED_DIRECTORY_RECORD,
  HOSTED_IDENTITY_RECORD,
  hostedRecords,
  waitForDirectorySync,
} from "./hosted.ts"
import { person } from "./fixtures.ts"
import { gateway } from "./gateway.ts"
import { realTimer, type Timer } from "./time.ts"
import { checkDeclaration } from "./world.ts"

const challengeOf = (verifier: string) =>
  createHash("sha256").update(verifier).digest().toString("base64url")

describe("hosted OIDC provider", () => {
  test("serves discovery, JWKS, PKCE code exchange, refresh rotation, and WorkOS directory endpoints", async () => {
    const idp = await startHostedOidc({ provider: "workos", ttl: 120 })
    try {
      const discovery = await fetch(`${idp.issuer}/.well-known/openid-configuration`)
      assert.equal(discovery.status, 200)
      const metadata = (await discovery.json()) as {
        issuer: string
        authorization_endpoint: string
        token_endpoint: string
        jwks_uri: string
      }
      assert.equal(metadata.issuer, idp.issuer)

      const jwks = await fetch(metadata.jwks_uri)
      assert.equal(jwks.status, 200)
      const keys = (await jwks.json()) as { keys: { kid: string; alg: string }[] }
      assert.equal(keys.keys.length, 1)
      assert.equal(keys.keys[0].alg, "ES256")

      idp.person("user_ada", { name: "Ada Admin" })
      idp.member("user_ada", "admin")
      idp.member("user_bea", "member")

      const verifier = "eval-pkce-verifier-value-1234567890"
      const redirect = "http://127.0.0.1:9/callback"
      const authorizeUrl = new URL(metadata.authorization_endpoint)
      authorizeUrl.searchParams.set("client_id", HOSTED_OIDC_CLIENT)
      authorizeUrl.searchParams.set("organization_id", HOSTED_OIDC_ORGANIZATION)
      authorizeUrl.searchParams.set("redirect_uri", redirect)
      authorizeUrl.searchParams.set("code_challenge", challengeOf(verifier))
      authorizeUrl.searchParams.set("code_challenge_method", "S256")
      authorizeUrl.searchParams.set("state", "st-1")
      authorizeUrl.searchParams.set("login_hint", "user_ada")

      const authorized = await fetch(authorizeUrl, { redirect: "manual" })
      assert.equal(authorized.status, 302)
      const location = new URL(authorized.headers.get("location") ?? "")
      const code = location.searchParams.get("code") ?? ""
      assert.ok(code.length > 0)
      assert.equal(location.searchParams.get("state"), "st-1")

      const tokenResponse = await fetch(metadata.token_endpoint, {
        method: "POST",
        headers: { "content-type": "application/x-www-form-urlencoded" },
        body: new URLSearchParams({
          grant_type: "authorization_code",
          code,
          code_verifier: verifier,
          redirect_uri: redirect,
        }),
      })
      assert.equal(tokenResponse.status, 200)
      const tokens = (await tokenResponse.json()) as {
        access_token: string
        id_token: string
        refresh_token: string
      }
      assert.ok(tokens.access_token.split(".").length === 3)
      assert.ok(tokens.id_token.split(".").length === 3)
      assert.ok(tokens.refresh_token.length > 0)

      const replay = await fetch(metadata.token_endpoint, {
        method: "POST",
        headers: { "content-type": "application/x-www-form-urlencoded" },
        body: new URLSearchParams({
          grant_type: "authorization_code",
          code,
          code_verifier: verifier,
          redirect_uri: redirect,
        }),
      })
      assert.equal(replay.status, 400)

      idp.throttle(1)
      const throttled = await fetch(metadata.token_endpoint, {
        method: "POST",
        headers: { "content-type": "application/x-www-form-urlencoded" },
        body: new URLSearchParams({
          grant_type: "refresh_token",
          refresh_token: tokens.refresh_token,
        }),
      })
      assert.equal(throttled.status, 429)

      const refreshed = await fetch(metadata.token_endpoint, {
        method: "POST",
        headers: { "content-type": "application/x-www-form-urlencoded" },
        body: new URLSearchParams({
          grant_type: "refresh_token",
          refresh_token: tokens.refresh_token,
        }),
      })
      assert.equal(refreshed.status, 200)
      const rotated = (await refreshed.json()) as { refresh_token: string }
      assert.notEqual(rotated.refresh_token, tokens.refresh_token)

      const unauth = await fetch(
        `${idp.issuer}/events?organization_id=${HOSTED_OIDC_ORGANIZATION}`,
      )
      assert.equal(unauth.status, 401)

      const events = await fetch(
        `${idp.issuer}/events?organization_id=${HOSTED_OIDC_ORGANIZATION}`,
        { headers: { authorization: `Bearer ${HOSTED_OIDC_API_KEY}` } },
      )
      assert.equal(events.status, 200)
      const eventList = (await events.json()) as { data: { id: string }[] }
      assert.equal(eventList.data.length, 2)

      const memberships = await fetch(
        `${idp.issuer}/user_management/organization_memberships`,
        { headers: { authorization: `Bearer ${HOSTED_OIDC_API_KEY}` } },
      )
      assert.equal(memberships.status, 200)
      const memberList = (await memberships.json()) as { data: { user_id: string }[] }
      assert.equal(memberList.data.length, 2)

      const user = await fetch(`${idp.issuer}/user_management/users/user_ada`, {
        headers: { authorization: `Bearer ${HOSTED_OIDC_API_KEY}` },
      })
      assert.equal(user.status, 200)
      const profile = (await user.json()) as { first_name: string; last_name: string }
      assert.equal(profile.first_name, "Ada")
      assert.equal(profile.last_name, "Admin")

      idp.remove("user_ada")
      const revokedRefresh = await fetch(metadata.token_endpoint, {
        method: "POST",
        headers: { "content-type": "application/x-www-form-urlencoded" },
        body: new URLSearchParams({
          grant_type: "refresh_token",
          refresh_token: rotated.refresh_token,
        }),
      })
      assert.equal(revokedRefresh.status, 400)
    } finally {
      await idp.close()
    }
  })

  test("waitForDirectorySync returns immediately for plain oidc and waits for two polls for workos", async () => {
    const oidc = await startHostedOidc({ provider: "oidc" })
    try {
      await waitForDirectorySync(oidc, realTimer(), 50)
    } finally {
      await oidc.close()
    }

    let now = 0
    const fakeTimer: Timer = {
      now: () => now,
      sleep: async (ms) => {
        now += ms
      },
    }
    const workos = await startHostedOidc({ provider: "workos", timer: fakeTimer })
    try {
      await assert.rejects(
        waitForDirectorySync(workos, fakeTimer, 100),
        /did not sync the provider directory/,
      )
    } finally {
      await workos.close()
    }
  })

  test("hostedRecords reports directory state and handles unreachable gateway", async () => {
    const idp = await startHostedOidc({ provider: "workos" })
    try {
      idp.member("user_eval_ada", "admin")
      const records = hostedRecords("http://127.0.0.1:1", idp)
      assert.deepEqual(records.records, [HOSTED_IDENTITY_RECORD, HOSTED_DIRECTORY_RECORD])
      const identity = await records.rows(HOSTED_IDENTITY_RECORD)
      assert.equal((identity[0].value as { status: number }).status, 0)
      const directory = await records.rows(HOSTED_DIRECTORY_RECORD)
      assert.deepEqual(
        (directory[0].value as { members: { userId: string; role: string }[] }).members,
        [{ userId: "user_eval_ada", role: "admin" }],
      )
    } finally {
      await idp.close()
    }
  })

  test("prepare closes the identity provider and cleans the directory when provisioning fails", async () => {
    const root = mkdtempSync(join(tmpdir(), "eval-hosted-fail-"))
    const fakeBinary = join(root, "nessa")
    writeFileSync(fakeBinary, "")
    let seenIssuer: string | undefined
    try {
      const variant = hosted({ executable: fakeBinary })
      await assert.rejects(
        variant.prepare({
          worldId: "w-fail",
          controlDir: join(root, "control"),
          build: "stress",
          run: (_command, _args, env) => {
            seenIssuer = env.NESSA_IDENTITY_ISSUER
            return { status: 1, stdout: "", stderr: "boom" }
          },
          runUntil: async () => ({ status: 1, stdout: "", stderr: "boom" }),
        }),
        /provisioning failed: boom/,
      )
      assert.ok(seenIssuer, "the provider was started before provisioning")
      await assert.rejects(fetch(`${seenIssuer}/.well-known/openid-configuration`))
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  })

  test("mints JWT iat/exp and WorkOS event created_at in Unix wall time when using realTimer", async () => {
    const timer = realTimer()
    const beforeMs = timer.wallNow ? timer.wallNow() : timer.now()
    const idp = await startHostedOidc({ provider: "workos", ttl: 120, timer })
    try {
      idp.member("user_wall", "member")
      const token = idp.token("user_wall")
      const payload = JSON.parse(
        Buffer.from(token.split(".")[1] ?? "", "base64url").toString("utf8"),
      ) as { iat: number; exp: number }
      const afterMs = timer.wallNow ? timer.wallNow() : timer.now()
      assert.ok(
        payload.iat >= Math.floor(beforeMs / 1000) &&
          payload.iat <= Math.ceil(afterMs / 1000),
        `expected wall-clock iat, got ${payload.iat}`,
      )
      assert.equal(payload.exp, payload.iat + 120)

      const eventsResponse = await fetch(
        `${idp.issuer}/events?organization_id=${HOSTED_OIDC_ORGANIZATION}`,
        { headers: { authorization: `Bearer ${HOSTED_OIDC_API_KEY}` } },
      )
      assert.equal(eventsResponse.status, 200)
      const body = (await eventsResponse.json()) as {
        data: readonly { created_at: string }[]
      }
      const createdAtMs = Date.parse(body.data[0]?.created_at ?? "")
      assert.ok(
        createdAtMs >= beforeMs - 1000 && createdAtMs <= afterMs + 1000,
        `expected wall-clock event created_at, got ${body.data[0]?.created_at}`,
      )
    } finally {
      await idp.close()
    }
  })
})

describe("hosted and people.window declarations", () => {
  test("checkDeclaration refuses role admin on a non-hosted gateway and accepts it on gateway.hosted()", () => {
    assert.throws(
      () =>
        checkDeclaration({
          needs: ["world.local"],
          gateway: gateway.local(),
          people: { owner: person({ role: "owner" }), ada: person({ role: "admin" }) },
        }),
      /only on a hosted gateway/,
    )
    assert.doesNotThrow(() =>
      checkDeclaration({
        needs: ["world.hosted"],
        gateway: gateway.hosted(),
        people: { owner: person({ role: "owner" }), ada: person({ role: "admin" }) },
      }),
    )
  })

  test("checkDeclaration refuses people.window without a gateway", () => {
    assert.throws(
      () => checkDeclaration({ needs: ["people.window"] }),
      /person's window opens on a gateway/,
    )
  })
})
