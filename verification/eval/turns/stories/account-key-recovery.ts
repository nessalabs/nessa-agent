import assert from "node:assert/strict"
import { generateKeyPairSync, sign } from "node:crypto"
import { readdirSync, readFileSync, rmSync } from "node:fs"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import { gateway, story, waitFor } from "../../src/index.ts"
import { realTimer } from "../../src/time.ts"
import { writeCloudConfig } from "../../desktop/nessa-cloud-config.ts"
import { PretendKeyService } from "../../desktop/pretend-key-service.ts"

const PASSPHRASE = "eval account key vault passphrase"
const ACCOUNT = "user_eval_account_key"
const EXPIRES = 2_100_000_000
const DATABASE = "account-key.db"

type Key = Parameters<typeof sign>[2]

function signed(context: string, claims: object, key: Key): string {
  const words = Buffer.from(JSON.stringify(claims), "utf8")
  const signature = sign(null, Buffer.concat([Buffer.from(context, "utf8"), words]), key)
  return `${words.toString("base64url")}.${signature.toString("base64url")}`
}

function admission(gatewayKey: string, key: Key): string {
  const claims = {
    user_id: ACCOUNT,
    gateway_key: gatewayKey,
    tier: "pro",
    max_gateways: 500,
    limits: {
      max_body_bytes: 262_144,
      max_header_bytes: 8_192,
      burst_per_min_per_hook: 60,
      daily_ingest_events: 1_000,
      daily_egress_bytes: 52_428_800,
      max_hooks_per_gateway: 10,
      max_gateways_per_user: 500,
      max_queued_events: 250,
      max_queued_bytes: 10_485_760,
      delivery_ttl_secs: 172_800,
    },
    iat: 1_750_000_000,
    exp: EXPIRES,
  }
  return signed("nessa-hooks-admission-v1\0", claims, key)
}

async function refusal(call: Promise<unknown>): Promise<string | undefined> {
  const { NessaAccountKeyError } = await import("@nessa/client")
  return call.then(
    () => assert.fail("the account key must refuse"),
    (cause: unknown) => {
      assert.ok(cause instanceof NessaAccountKeyError, String(cause))
      return cause.refusal
    },
  )
}

export default story(
  {
    rule: "KEYRUN-011",
    scenario: "made-kept-and-recovered",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519")
    const issuer = publicKey.export({ format: "der", type: "spki" }).subarray(-32)
    const keys = new PretendKeyService()
    let accountToken = ""
    let origin = ""
    const cloud = createServer((req, res) => {
      if (keys.answers(req, res)) return
      const asked = new URL(req.url ?? "/", "http://127.0.0.1")
      if (asked.pathname !== "/desktop/enroll") {
        res.writeHead(404).end()
        return
      }
      const issuedAtMs = realTimer().wallNow!()
      const claims = {
        kind: "account",
        account: ACCOUNT,
        device: asked.searchParams.get("device"),
        issuedAtMs,
        expiresAtMs: issuedAtMs + 86_400_000,
      }
      accountToken = signed("nessa-cloud-token-v1\0", claims, privateKey)
      keys.accepts(accountToken)
      const bundle = {
        userId: ACCOUNT,
        username: "eval-keys",
        email: "eval-keys@example.com",
        tier: "pro",
        expiresAt: EXPIRES,
        hooksUrl: origin,
        relayUrl: "127.0.0.1:443",
        hooksAdmissionToken: admission(
          asked.searchParams.get("gateway_key") ?? "",
          privateKey,
        ),
        accountToken,
      }
      const back = new URL(asked.searchParams.get("redirect_uri") ?? "")
      back.searchParams.set("state", asked.searchParams.get("state") ?? "")
      back.searchParams.set(
        "bundle",
        Buffer.from(JSON.stringify(bundle), "utf8").toString("base64url"),
      )
      res.writeHead(302, { location: back.toString() }).end()
    })
    await new Promise<void>((resolve) => cloud.listen(0, "127.0.0.1", resolve))
    origin = `http://127.0.0.1:${(cloud.address() as AddressInfo).port}`
    const config = writeCloudConfig(
      world.server.directory,
      origin,
      issuer.toString("hex"),
    )
    const restarted = async () => {
      await world.server.restart({ env: { NESSA_CLOUD_APP: config } })
      return people.owner.client()
    }
    const filesNamed = (part: string) =>
      readdirSync(world.server.directory, { recursive: true, encoding: "utf8" })
        .filter((entry) => entry.replaceAll("\\", "/").includes(part))
        .map((entry) => join(world.server.directory, entry))

    try {
      let owner = await restarted()
      assert.equal(await refusal(owner.accountKey.status()), "vault_locked")
      await owner.vault.setup(PASSPHRASE)
      assert.equal(await refusal(owner.accountKey.status()), "nessa_cloud_not_connected")

      const { signIn } = await owner.nessaCloud.signIn()
      assert.ok(signIn?.url !== undefined)
      assert.equal((await fetch(signIn.url)).status, 200)
      await waitFor(
        () => owner.nessaCloud.status(),
        (status) => {
          assert.notEqual(status.signIn?.state, "failed")
          return status.state === "connected"
        },
        abort,
        "the pretend Nessa Cloud to be connected",
      )
      assert.deepEqual(await owner.accountKey.status(), {
        state: "none",
        serverAccess: false,
      })
      assert.equal(
        await refusal(owner.accountKey.create({ requestId: "too-early" })),
        "recovery_code_missing",
      )

      const { code } = await owner.vault.makeRecoveryCode()
      await owner.vault.confirmRecoveryCode(code)
      const made = await owner.accountKey.create({ requestId: "make" })
      assert.equal(made.status.state, "ready")
      const { devices } = await owner.accountKey.devices()
      assert.deepEqual(
        devices.map((device) => device.thisDevice),
        [true],
      )

      owner = await restarted()
      assert.equal(await refusal(owner.accountKey.status()), "vault_locked")
      await owner.vault.unlock(PASSPHRASE)
      assert.equal((await owner.accountKey.status()).state, "ready")
      assert.equal(
        await refusal(
          owner.accountKey.setServerAccess({
            requestId: "servers",
            on: true,
            confirmed: false,
          }),
        ),
        "not_confirmed",
      )

      await owner.vault.lock()
      const databases = filesNamed(DATABASE)
      assert.ok(databases.length > 0)
      for (const path of databases) rmSync(path, { force: true })
      owner = await restarted()
      await owner.vault.unlock(PASSPHRASE)
      assert.equal((await owner.accountKey.status()).state, "missing")
      const wrong = "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG"
      assert.equal(
        await refusal(
          owner.accountKey.recover({ requestId: "wrong", recoveryCode: wrong }),
        ),
        "recovery_code_wrong",
      )
      await owner.accountKey.recover({ requestId: "back", recoveryCode: code })
      await waitFor(
        () => owner.accountKey.status(),
        (status) => status.state === "ready",
        abort,
        "the gateway to finish getting back in by itself",
      )

      const history = filesNamed("audit/account-key/").map((path) =>
        readFileSync(path, "utf8"),
      )
      assert.ok(history.some((text) => text.includes('"make-account-key"')))
      assert.ok(history.some((text) => text.includes('"recover"')))
      for (const text of [...history, ...keys.bodies]) {
        assert.ok(!text.includes(accountToken) && !text.includes(code))
      }
    } finally {
      cloud.closeAllConnections()
      await new Promise<void>((resolve) => cloud.close(() => resolve()))
    }
  },
)
