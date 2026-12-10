import assert from "node:assert/strict"
import {
  createCipheriv,
  createHash,
  createHmac,
  createPublicKey,
  diffieHellman,
  generateKeyPairSync,
  hkdfSync,
  randomBytes,
  sign,
  verify,
} from "node:crypto"
import { readdirSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import { zstdCompressSync } from "node:zlib"
import type { WebSocket } from "ws"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openSettingsTab } from "../../src/window-settings.ts"
import { settled } from "../conversations.ts"

const ADMISSION_CONTEXT = Buffer.from("nessa-hooks-admission-v1\0", "utf8")
const WS_CHALLENGE_CONTEXT = Buffer.from("nessa-hooks-ws-v1\0", "utf8")
const ENVELOPE_AAD_PREFIX = Buffer.from("nessa-hooks-v1", "utf8")
const ENVELOPE_INFO = Buffer.from("nessa-hooks-hpke-v1", "utf8")
const KEM_SUITE_ID = Buffer.from([0x4b, 0x45, 0x4d, 0x00, 0x20])
const HPKE_SUITE_ID = Buffer.from([
  0x48, 0x50, 0x4b, 0x45, 0x00, 0x20, 0x00, 0x01, 0x00, 0x03,
])
const HPKE_VERSION = Buffer.from("HPKE-v1", "utf8")
const X25519_SPKI_PREFIX = Buffer.from("302a300506032b656e032100", "hex")
const ED25519_SPKI_PREFIX = Buffer.from("302a300506032b6570032100", "hex")

function hkdfExtract(salt: Buffer, ikm: Buffer): Buffer {
  const key = salt.length === 0 ? Buffer.alloc(32, 0) : salt
  return createHmac("sha256", key).update(ikm).digest()
}

function labeledExtract(
  suiteId: Buffer,
  salt: Buffer,
  label: string,
  ikm: Buffer,
): Buffer {
  const labeledIkm = Buffer.concat([
    HPKE_VERSION,
    suiteId,
    Buffer.from(label, "utf8"),
    ikm,
  ])
  return hkdfExtract(salt, labeledIkm)
}

function labeledExpand(
  suiteId: Buffer,
  prk: Buffer,
  label: string,
  info: Buffer,
  length: number,
): Buffer {
  const lenBuf = Buffer.alloc(2)
  lenBuf.writeUInt16BE(length, 0)
  const labeledInfo = Buffer.concat([
    lenBuf,
    HPKE_VERSION,
    suiteId,
    Buffer.from(label, "utf8"),
    info,
  ])
  const out = Buffer.alloc(length)
  let prev = Buffer.alloc(0)
  let offset = 0
  let counter = 1
  while (offset < length) {
    const block = createHmac("sha256", prk)
      .update(prev)
      .update(labeledInfo)
      .update(Buffer.from([counter]))
      .digest()
    const take = Math.min(block.length, length - offset)
    block.copy(out, offset, 0, take)
    offset += take
    prev = block
    counter += 1
  }
  void hkdfSync
  return out
}

function padmePaddedLen(len: number): number {
  if (len <= 64) return 64
  const e = 31 - Math.clz32(len)
  const s = 31 - Math.clz32(e) + 1
  const lastBits = Math.max(0, e - s)
  if (lastBits === 0) return len
  const mask = (1 << lastBits) - 1
  return (len + mask) & ~mask
}

function buildEnvelopeAad(
  gatewayKey: Buffer,
  keyId: Buffer,
  hookId: string,
  seq: bigint,
  receivedAt: bigint,
): Buffer {
  const hookBytes = Buffer.from(hookId, "utf8")
  const hookLen = Buffer.alloc(2)
  hookLen.writeUInt16BE(hookBytes.length, 0)
  const seqBuf = Buffer.alloc(8)
  seqBuf.writeBigUInt64BE(seq, 0)
  const tsBuf = Buffer.alloc(8)
  tsBuf.writeBigUInt64BE(receivedAt, 0)
  return Buffer.concat([
    ENVELOPE_AAD_PREFIX,
    gatewayKey,
    keyId,
    hookLen,
    hookBytes,
    seqBuf,
    tsBuf,
  ])
}

function sealWebhookEnvelope(params: {
  recipientPk: Buffer
  gatewayKey: Buffer
  keyId: Buffer
  hookId: string
  seq: bigint
  receivedAt: bigint
  envelope: {
    method: string
    path: string
    headers: [string, number[]][]
    body: number[]
  }
}): Buffer {
  const compressed = zstdCompressSync(
    Buffer.from(JSON.stringify(params.envelope), "utf8"),
  )
  const paddedLen = padmePaddedLen(4 + compressed.length)
  const plaintext = Buffer.alloc(paddedLen, 0)
  plaintext.writeUInt32BE(compressed.length, 0)
  compressed.copy(plaintext, 4)

  const eph = generateKeyPairSync("x25519")
  const ephSpki = eph.publicKey.export({ format: "der", type: "spki" })
  const encappedPk = Buffer.from(ephSpki.subarray(ephSpki.length - 32))
  const recipientKeyObj = createPublicKey({
    key: Buffer.concat([X25519_SPKI_PREFIX, params.recipientPk]),
    format: "der",
    type: "spki",
  })
  const dh = diffieHellman({ privateKey: eph.privateKey, publicKey: recipientKeyObj })
  const kemContext = Buffer.concat([encappedPk, params.recipientPk])
  const eaePrk = labeledExtract(KEM_SUITE_ID, Buffer.alloc(0), "eae_prk", dh)
  const sharedSecret = labeledExpand(
    KEM_SUITE_ID,
    eaePrk,
    "shared_secret",
    kemContext,
    32,
  )

  const pskIdHash = labeledExtract(
    HPKE_SUITE_ID,
    Buffer.alloc(0),
    "psk_id_hash",
    Buffer.alloc(0),
  )
  const infoHash = labeledExtract(
    HPKE_SUITE_ID,
    Buffer.alloc(0),
    "info_hash",
    ENVELOPE_INFO,
  )
  const ksContext = Buffer.concat([Buffer.from([0x00]), pskIdHash, infoHash])
  const secretPrk = labeledExtract(HPKE_SUITE_ID, sharedSecret, "secret", Buffer.alloc(0))
  const aeadKey = labeledExpand(HPKE_SUITE_ID, secretPrk, "key", ksContext, 32)
  const baseNonce = labeledExpand(HPKE_SUITE_ID, secretPrk, "base_nonce", ksContext, 12)

  const aad = buildEnvelopeAad(
    params.gatewayKey,
    params.keyId,
    params.hookId,
    params.seq,
    params.receivedAt,
  )
  const cipher = createCipheriv("chacha20-poly1305", aeadKey, baseNonce, {
    authTagLength: 16,
  })
  cipher.setAAD(aad, { plaintextLength: plaintext.length })
  const ct = Buffer.concat([
    cipher.update(plaintext),
    cipher.final(),
    cipher.getAuthTag(),
  ])
  return Buffer.concat([encappedPk, ct])
}

export default story(
  {
    rule: "NCHOOK-003",
    scenario: "webhooks-settings-tab-creates-and-revokes-hook",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const { publicKey: issuerPub, privateKey: issuerPriv } =
      generateKeyPairSync("ed25519")
    const spki = issuerPub.export({ format: "der", type: "spki" })
    const rawIssuerPublicKeyHex = Buffer.from(spki.subarray(spki.length - 32)).toString(
      "hex",
    )

    let hooksOrigin = ""
    let enrolledGatewayKey = Buffer.alloc(0)
    const registeredHooks = new Map<string, { inboxPk: Buffer; sigHeader: string }>()
    const activeSockets = new Set<WebSocket>()
    const ackedSeqs: number[] = []

    const { WebSocketServer } = await import("ws")
    const wss = new WebSocketServer({ noServer: true })
    wss.on("connection", (ws: WebSocket) => {
      const challenge = randomBytes(32)
      ws.send(Buffer.concat([Buffer.from([0x01]), challenge]))
      let authenticated = false
      ws.on("message", (raw: Buffer) => {
        const buf = Buffer.isBuffer(raw) ? raw : Buffer.from(raw)
        if (!authenticated) {
          if (buf.length !== 105 || buf[0] !== 0x02) {
            ws.close()
            return
          }
          const gwKey = buf.subarray(1, 33)
          const sig = buf.subarray(33, 97)
          const edPub = createPublicKey({
            key: Buffer.concat([ED25519_SPKI_PREFIX, gwKey]),
            format: "der",
            type: "spki",
          })
          const ok = verify(
            null,
            Buffer.concat([WS_CHALLENGE_CONTEXT, gwKey, challenge]),
            edPub,
            sig,
          )
          if (!ok) {
            ws.close()
            return
          }
          authenticated = true
          activeSockets.add(ws)
          return
        }
        if (buf.length >= 3 && buf[0] === 0x04) {
          const count = buf.readUInt16BE(1)
          for (let i = 0; i < count; i += 1) {
            const seq = Number(buf.readBigUInt64BE(3 + i * 8))
            ackedSeqs.push(seq)
          }
        }
      })
      ws.on("close", () => {
        activeSockets.delete(ws)
      })
    })

    const cloudServer = createServer((req, res) => {
      const parsed = new URL(req.url ?? "/", "http://127.0.0.1")
      if (parsed.pathname === "/desktop/enroll") {
        const gatewayKey = parsed.searchParams.get("gateway_key") ?? ""
        enrolledGatewayKey = Buffer.from(gatewayKey, "hex")
        const redirectUri = parsed.searchParams.get("redirect_uri") ?? ""
        const state = parsed.searchParams.get("state") ?? ""
        const exp = 2_100_000_000
        const claims = {
          user_id: "user_eval_hooks_1",
          gateway_key: gatewayKey,
          tier: "pro",
          max_gateways: 500,
          limits: {
            max_body_bytes: 1_048_576,
            max_header_bytes: 16_384,
            burst_per_min_per_hook: 300,
            daily_ingest_events: 20_000,
            daily_egress_bytes: 2_147_483_648,
            max_hooks_per_gateway: 100,
            max_gateways_per_user: 500,
            max_queued_events: 2_000,
            max_queued_bytes: 104_857_600,
            delivery_ttl_secs: 604_800,
          },
          iat: 1_750_000_000,
          exp,
        }
        const payloadBytes = Buffer.from(JSON.stringify(claims), "utf8")
        const signature = sign(
          null,
          Buffer.concat([ADMISSION_CONTEXT, payloadBytes]),
          issuerPriv,
        )
        const admissionToken = `${payloadBytes.toString("base64url")}.${signature.toString("base64url")}`
        const bundle = Buffer.from(
          JSON.stringify({
            userId: "user_eval_hooks_1",
            username: "hooks-octo",
            email: "hooks-octo@example.com",
            tier: "pro",
            expiresAt: exp,
            hooksUrl: hooksOrigin,
            hooksAdmissionToken: admissionToken,
          }),
          "utf8",
        ).toString("base64url")
        const callback = new URL(redirectUri)
        callback.searchParams.set("state", state)
        callback.searchParams.set("bundle", bundle)
        res.writeHead(302, { location: callback.toString() }).end()
        return
      }

      if (req.method === "POST" && parsed.pathname === "/v1/hooks") {
        const chunks: Buffer[] = []
        req.on("data", (c: Buffer) => chunks.push(c))
        req.on("end", () => {
          const body = JSON.parse(Buffer.concat(chunks).toString("utf8")) as {
            inbox_pk: string
            require_signature_header?: string
          }
          const hookId = `whk_eval_${registeredHooks.size + 1}`
          registeredHooks.set(hookId, {
            inboxPk: Buffer.from(body.inbox_pk, "hex"),
            sigHeader: body.require_signature_header ?? "x-hub-signature-256",
          })
          res.writeHead(201, { "content-type": "application/json" }).end(
            JSON.stringify({
              ok: true,
              hookId,
              url: `${hooksOrigin}/hooks/${hookId}`,
              cell: "local",
              tier: "pro",
            }),
          )
        })
        return
      }

      if (req.method === "DELETE" && parsed.pathname.startsWith("/v1/hooks/")) {
        const hookId = parsed.pathname.slice("/v1/hooks/".length)
        registeredHooks.delete(hookId)
        res
          .writeHead(200, { "content-type": "application/json" })
          .end(JSON.stringify({ ok: true }))
        return
      }

      if (req.method === "GET" && parsed.pathname === "/v1/quota") {
        res.writeHead(200, { "content-type": "application/json" }).end(
          JSON.stringify({
            ok: true,
            quota: {
              tier: "pro",
              daily_ingest_used: 1,
              daily_ingest_limit: 20_000,
              daily_egress_used_bytes: 512,
              daily_egress_limit_bytes: 2_147_483_648,
              queued_events: 0,
              queued_events_limit: 2_000,
              queued_bytes: 0,
              queued_bytes_limit: 104_857_600,
            },
          }),
        )
        return
      }

      res.writeHead(404).end()
    })

    cloudServer.on("upgrade", (req, socket, head) => {
      const parsed = new URL(req.url ?? "/", "http://127.0.0.1")
      if (parsed.pathname !== "/v1/inbox/stream") {
        socket.destroy()
        return
      }
      wss.handleUpgrade(req, socket, head, (ws) => {
        wss.emit("connection", ws, req)
      })
    })

    await new Promise<void>((resolve) => cloudServer.listen(0, "127.0.0.1", resolve))
    const port = (cloudServer.address() as AddressInfo).port
    hooksOrigin = `http://127.0.0.1:${port}`

    try {
      const configPath = join(world.server.directory, "nessa-cloud-webhooks-eval.json")
      writeFileSync(
        configPath,
        JSON.stringify({
          webUrl: hooksOrigin,
          hooksUrl: hooksOrigin,
          devicesUrl: hooksOrigin,
          issuerPublicKey: rawIssuerPublicKeyHex,
        }),
      )
      await world.server.restart({ env: { NESSA_CLOUD_APP: configPath } })

      const ownerApp = await people.owner.app()
      const ownerClient = await people.owner.client()
      const vault = await ownerClient.vault.status()
      const passphrase = "eval-nessa-cloud-webhooks-passphrase"
      if (vault.state === "unconfigured") {
        await ownerClient.vault.setup(passphrase)
      } else if (vault.state === "locked") {
        await ownerClient.vault.unlock(passphrase)
      }

      const conversationId = (await ownerApp.conversation.create({ agent: "codex" }))
        .conversationId
      await ownerApp.conversation.submit(
        ownerApp.conversation.prepare(conversationId, "Webhook target chat"),
      )
      assert.equal(
        await settled(ownerApp, conversationId, "Webhook target chat", abort),
        "completed",
      )

      const window = await people.owner.window("chromium")
      const page = window.page

      await openSettingsTab(page, abort, "Connections", "Webhooks")
      const signInFromWebhooks = page.locator('[data-webhooks="sign-in"]')
      await waitFor(
        () => signInFromWebhooks.count(),
        (count) => count === 1,
        abort,
        "Webhooks tab to prompt Nessa Cloud sign-in while signed out",
      )
      await signInFromWebhooks.click()

      const googleBtn = page.locator('[data-nessa-cloud-provider="google"]')
      await waitFor(
        () => googleBtn.count(),
        (count) => count === 1,
        abort,
        "Sign-in dialog provider choices to appear",
      )
      const popupPromise = page.context().waitForEvent("page")
      await googleBtn.click()
      const popup = await popupPromise
      await popup.waitForLoadState("domcontentloaded")
      const popupText = await popup.locator("body").innerText()
      assert.match(popupText, /Nessa is connected to Nessa Cloud/)
      await popup.close()

      const openCreateBtn = page.locator('[data-webhooks="open-create"]')
      await waitFor(
        () => openCreateBtn.count(),
        (count) => count === 1,
        abort,
        "Webhooks tab to transition to connected Create webhook… view",
      )
      await openCreateBtn.click()

      const labelInput = page.locator('[data-webhooks="label-input"]')
      await waitFor(
        () => labelInput.count(),
        (count) => count === 1,
        abort,
        "Create webhook dialog to open",
      )
      await labelInput.fill("GitHub PR webhook")
      const convChoice = page.locator('[data-webhooks="conversation-choice"]')
      if ((await convChoice.count()) > 0) {
        if ((await convChoice.getAttribute("data-choice")) !== conversationId) {
          await convChoice.click()
          await page
            .locator(`[role="menuitemradio"][data-value="${conversationId}"]`)
            .click()
        }
      } else {
        await page.locator('[data-webhooks="conversation-input"]').fill(conversationId)
      }
      await page.locator('[data-webhooks="submit-create"]').click()

      const secretPre = page.locator('[data-webhooks="created-secret"]')
      await waitFor(
        () => secretPre.count(),
        (count) => count === 1,
        abort,
        "One-time signing secret to render",
      )
      const signingSecretHex = (await secretPre.innerText()).trim()
      assert.equal(signingSecretHex.length, 64)
      await page.locator('[data-webhooks="done"]').click()

      await waitFor(
        () => activeSockets.size,
        (size) => size === 1,
        abort,
        "Gateway binary WebSocket stream to connect after hook creation",
      )

      const hookId = "whk_eval_1"
      const hookInfo = registeredHooks.get(hookId)
      assert.ok(hookInfo, "hook registered on local inbox")
      const keyId = createHash("sha256").update(hookInfo.inboxPk).digest().subarray(0, 8)
      const receivedAt = 1_750_000_200n
      const payloadJson = JSON.stringify({
        action: "opened",
        repository: { full_name: "nessalabs/nessa-agent" },
        sender: { login: "octocat" },
        pull_request: {
          title: "HPKE live webhook delivery",
          html_url: "https://github.com/nessalabs/nessa-agent/pull/999",
        },
      })
      const rawBody = Buffer.from(payloadJson, "utf8")
      const hmacHex = createHmac("sha256", Buffer.from(signingSecretHex, "utf8"))
        .update(rawBody)
        .digest("hex")

      const sealed = sealWebhookEnvelope({
        recipientPk: hookInfo.inboxPk,
        gatewayKey: enrolledGatewayKey,
        keyId,
        hookId,
        seq: 1n,
        receivedAt,
        envelope: {
          method: "POST",
          path: `/hooks/${hookId}`,
          headers: [
            ["x-github-event", [...Buffer.from("pull_request", "utf8")]],
            ["x-github-delivery", [...Buffer.from("eval_deliv_1", "utf8")]],
            ["x-hub-signature-256", [...Buffer.from(`sha256=${hmacHex}`, "utf8")]],
          ],
          body: [...rawBody],
        },
      })

      const hookBytes = Buffer.from(hookId, "utf8")
      const header = Buffer.alloc(27 + hookBytes.length)
      header.writeUInt8(0x03, 0)
      header.writeBigUInt64BE(1n, 1)
      header.writeBigUInt64BE(receivedAt, 9)
      keyId.copy(header, 17)
      header.writeUInt16BE(hookBytes.length, 25)
      hookBytes.copy(header, 27)
      const deliveryFrame = Buffer.concat([header, sealed])

      for (const ws of activeSockets) {
        ws.send(deliveryFrame)
      }

      await waitFor(
        () => ackedSeqs.includes(1),
        (acked) => acked,
        abort,
        "Gateway to decrypt, verify HMAC, admit turn, and selectively ACK seq 1",
      )

      await waitFor(
        async () => {
          const read = await ownerApp.conversation.read(conversationId)
          return JSON.stringify(read)
        },
        (serialized) => serialized.includes("HPKE live webhook delivery"),
        abort,
        "Target conversation to contain admitted encrypted webhook turn",
      )

      await page.locator(`[data-webhooks="more-${hookId}"]`).click()
      await page.locator(`[data-webhooks="revoke-${hookId}"]`).click()
      const confirmRevoke = page.locator('[data-webhooks="confirm-revoke"]')
      await waitFor(
        () => confirmRevoke.count(),
        (count) => count === 1,
        abort,
        "Revoke confirmation dialog to open",
      )
      await confirmRevoke.click()
      await waitFor(
        () => page.locator(`[data-webhook-row="${hookId}"]`).count(),
        (count) => count === 0,
        abort,
        "Revoked webhook row to disappear",
      )

      const auditFiles = readdirSync(world.server.directory, {
        recursive: true,
        encoding: "utf8",
      }).filter((entry) => entry.replaceAll("\\", "/").includes("audit/nessa-cloud/"))
      assert.ok(auditFiles.some((name) => name.endsWith("-hook-created.json")))
      assert.ok(auditFiles.some((name) => name.endsWith("-hook-delivery-admitted.json")))
      assert.ok(auditFiles.some((name) => name.endsWith("-hook-revoked.json")))

      assert.deepEqual(window.errors(), [])
    } finally {
      for (const ws of activeSockets) ws.close()
      wss.close()
      cloudServer.closeAllConnections()
      await new Promise<void>((resolve) => cloudServer.close(() => resolve()))
    }
  },
)
