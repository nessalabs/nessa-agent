import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import type { Browser, Page, Route, WebSocketRoute } from "playwright"
import agentsDescribed from "../../../../protocol/defaults/agents-described.json" with { type: "json" }
import { repoRoot } from "../../src/capabilities.ts"
import { gateway, story, waitFor } from "../../src/index.ts"

const WIRE_CODES = [
  "share_target_not_paired",
  "share_grant_changed",
  "this-session",
  "another-session",
  "invalid_request",
  "conversation_not_found",
  "drive_policy_unenforceable",
  "temporarily_unavailable",
  "forbidden",
  "unauthorized",
  "read_only_tools",
  "no_shell",
  "not-paired",
  "unanswered",
] as const

const CONVERSATION_ID = "00000000-0000-4000-8000-0000000000a1"
const TITLE = "Release notes"

const SEL = {
  shareDialog: "[data-share-dialog]",
  shareNotice: "[data-share-notice]",
  shareForm: "[data-share-form]",
  shareReadFailure: "[data-share-read-failure]",
  shareTargets: "[data-share-targets]",
  shareRole: "[data-share-role]",
  sharePresets: "[data-share-presets]",
  shareHosts: "[data-share-hosts]",
  shareNotes: "[data-share-notes]",
  shareEmpty: '[data-share-targets="none"]',
  shareLinkDevice: '[data-share-action="link-device"]',
  shareReason: "[data-share-reason]",
  settingsLinkedDevices: '#settings-panel [data-setting="linked-devices"]',
  menu: '[role="menu"]',
  menuItem: '[role^="menuitem"]',
  sessionListRowFor: (id: string) => `.workspace-list [data-session-row="${id}"]`,
  shareAction: (action: string) => `[data-share-action="${action}"]`,
  shareGrant: (credentialId: string) => `[data-share-grant="${credentialId}"]`,
  sharePattern: (list: string) => `[data-share-pattern="${list}"]`,
} as const

type ShareGrant = {
  readonly credentialId: string
  readonly capabilities: readonly string[]
  readonly policy?: Record<string, unknown>
  readonly policyRevision: number
  readonly grantedAtMs: number
}

type ShareScenario = {
  readonly devices?: readonly ReturnType<typeof credential>[]
  readonly grants?: readonly ShareGrant[]
  readonly refuseShare?: string
  readonly holdShare?: boolean
}

type SentRpc = {
  readonly method: string
  readonly params: Record<string, unknown>
}

const grant = (action: string) => ({
  action,
  resource: { organizationId: "personal", id: "gateway" },
})

const SESSION_READY = {
  version: 1,
  gatewayId: "gateway",
  buildVersion: "0.2.1",
  principalId: "owner",
  organizationId: "personal",
  membershipId: "membership",
  credentialId: "owner-credential",
  audienceId: "gateway",
  expiresAt: 2_000_000_000,
  grants: [
    grant("conversation.read"),
    grant("conversation.write"),
    grant("credential.manage"),
  ],
  complete: true,
  methods: [
    "server.health",
    "channel.list",
    "apps.installed",
    "auth.session",
    "agents.list",
    "agents.subscribe",
    "agents.unsubscribe",
    "conversation.subscribeList",
    "conversation.unsubscribe",
    "conversation.shares",
    "conversation.share",
    "conversation.unshare",
    "credential.list",
    "pairing.pending",
    "pairing.tunnel",
  ],
}

const LISTED = {
  conversationId: CONVERSATION_ID,
  title: TITLE,
  preview: "Ready for review",
  createdAtMs: 1_700_000_000_000,
  updatedAtMs: 1_700_000_100_000,
  running: false,
  archived: false,
}

const agentsList = {
  defaultAgent: "claude",
  nativeHooks: { claude: "off", codex: "off" },
  catalog: { revision: 1, source: "baseline", overrideState: "none" },
  snapshotId: 1,
  gatewayEpoch: "0123456789abcdef0123456789abcdef",
  launchSources: [],
  runtimes: [],
  agents: [
    {
      agent: "claude",
      launchSource: "default",
      defaultModel: "claude-sonnet-5",
      models: [
        {
          modelId: "claude-sonnet-5",
          displayName: "Claude Sonnet 5",
          maxContextWindowTokens: 200000,
          reasoning: true,
          imageInput: true,
          approvalModes: [
            {
              id: "ask",
              name: "Provider asks",
              description: "The provider requests approval where required.",
            },
          ],
          effortLevels: [],
          fastMode: false,
        },
      ],
    },
  ],
}

function credential(id: string, actions: readonly string[], issuedAt = 1_700_000_000) {
  return {
    id,
    principalId: "owner",
    organizationId: "personal",
    audienceId: "gateway",
    issuedAt,
    expiresAt: null,
    revokedAt: null,
    grants: actions.map(grant),
  }
}

const DEVICES = [
  credential("device-phone-0001", ["conversation.read"], 1_700_000_000),
  credential("device-tablet-0002", ["conversation.read"], 1_710_000_000),
  credential("owner-credential", ["conversation.read", "credential.manage"]),
]

const protocol = JSON.parse(
  readFileSync(join(repoRoot, "protocol/product/v1.json"), "utf8"),
) as {
  readonly $defs: {
    readonly ConversationSharesParams: {
      readonly properties: { readonly pageSize: { readonly maximum: number } }
    }
  }
}
const SHARE_PAGE_SIZE =
  protocol.$defs.ConversationSharesParams.properties.pageSize.maximum

function scriptedGateway(scenario: ShareScenario, nowMs: () => number) {
  let revision = 2
  let catalogue = 1
  let grants: ShareGrant[] = [
    ...(scenario.grants ?? [
      {
        credentialId: "device-phone-0001",
        capabilities: ["read", "comment", "drive"],
        policy: { preset: "read_only_tools" },
        policyRevision: revision,
        grantedAtMs: 1_700_000_000_000,
      },
    ]),
  ]
  let subscriptions = 0
  const sent: SentRpc[] = []
  const unexpected: string[] = []
  const held: (() => void)[] = []
  let holdingReads = false
  let failingReads = false

  function expected(params: Record<string, unknown>) {
    const before = grants.find((each) => each.credentialId === params.credentialId)
    const stale =
      params.expectedPolicyRevision !== undefined &&
      (before?.policyRevision ?? 0) !== params.expectedPolicyRevision
    return { before, stale }
  }

  const changed = {
    ok: false,
    error: { code: "share_grant_changed", message: "changed" },
  }

  function share(params: Record<string, unknown>) {
    const { before, stale } = expected(params)
    if (stale) return changed
    const nextCaps = (params.capabilities as readonly string[] | undefined) ?? []
    const same =
      before &&
      JSON.stringify([...before.capabilities].sort()) ===
        JSON.stringify([...nextCaps].sort()) &&
      JSON.stringify(before.policy) === JSON.stringify(params.policy)
    if (same) {
      return {
        ok: true,
        payload: {
          requestId: params.requestId,
          applied: false,
          policyRevision: before.policyRevision,
        },
      }
    }
    revision += 1
    if (!before) catalogue += 1
    const next: ShareGrant = {
      credentialId: String(params.credentialId),
      capabilities: nextCaps,
      ...(params.policy ? { policy: params.policy as Record<string, unknown> } : {}),
      policyRevision: revision,
      grantedAtMs: before?.grantedAtMs ?? 1_760_000_000_000,
    }
    grants = before
      ? grants.map((each) => (each === before ? next : each))
      : [...grants, next]
    return {
      ok: true,
      payload: { requestId: params.requestId, applied: true, policyRevision: revision },
    }
  }

  function sharesPage(params: Record<string, unknown>) {
    const pageSize = params.pageSize
    if (
      typeof pageSize !== "number" ||
      !Number.isInteger(pageSize) ||
      pageSize < 1 ||
      pageSize > SHARE_PAGE_SIZE
    ) {
      return { ok: false, error: { code: "invalid_request", message: "page" } }
    }
    let start = 0
    const cursor = params.cursor as
      { readonly grantedAtMs: number; readonly credentialId: string } | undefined
    if (cursor) {
      const at = grants.findIndex(
        (each) =>
          each.grantedAtMs === cursor.grantedAtMs &&
          each.credentialId === cursor.credentialId,
      )
      start = at < 0 ? grants.length : at + 1
    }
    const items = grants.slice(start, start + pageSize)
    const last = items[items.length - 1]
    const more = start + items.length < grants.length
    return {
      ok: true,
      payload: {
        items,
        changeRevision: catalogue,
        ...(more && last
          ? { cursor: { grantedAtMs: last.grantedAtMs, credentialId: last.credentialId } }
          : {}),
      },
    }
  }

  function reply(method: string, params: Record<string, unknown>) {
    switch (method) {
      case "server.health":
        return { ok: true, payload: { ok: true, runtimeStatus: "ready", uptimeMs: 1 } }
      case "channel.list":
        return { ok: true, payload: { channels: [], complete: true } }
      case "apps.installed":
        return { ok: true, payload: { apps: [] } }
      case "auth.session":
        return { ok: true, payload: SESSION_READY }
      case "agents.describe":
        return { ok: true, payload: agentsDescribed }
      case "voice.status":
        return { ok: true, payload: { keySaved: false, model: "gpt-realtime" } }
      case "agents.list":
        return { ok: true, payload: agentsList }
      case "agents.subscribe":
        subscriptions += 1
        return { ok: true, payload: { subscriptionId: String(subscriptions) } }
      case "agents.unsubscribe":
        return {
          ok: true,
          payload: { subscriptionId: String(params.subscriptionId ?? "") },
        }
      case "conversation.subscribeList":
        subscriptions += 1
        return { ok: true, payload: { subscriptionId: String(subscriptions) } }
      case "conversation.unsubscribe":
        return { ok: true, payload: {} }
      case "conversation.subscribe":
        return {
          ok: false,
          error: { code: "temporarily_unavailable", message: "not read" },
        }
      case "credential.list":
        return { ok: true, payload: { credentials: scenario.devices ?? DEVICES } }
      case "pairing.tunnel":
        return {
          ok: true,
          payload: {
            enabled: false,
            mode: "quick",
            hasToken: false,
            ingress: "127.0.0.1:47651",
            status: "off",
          },
        }
      case "terminal.list":
        return { ok: true, payload: { terminals: [] } }
      case "accountKey.status":
        return {
          ok: false,
          error: {
            code: "nessa_cloud_not_configured",
            message: "nessa_cloud_not_configured",
          },
        }
      case "pairing.pending":
        return { ok: true, payload: { complete: true, items: [] } }
      case "conversation.shares": {
        if (failingReads) {
          return {
            ok: false,
            error: { code: "temporarily_unavailable", message: "busy" },
          }
        }
        const answer = () => sharesPage(params)
        if (!holdingReads) return answer()
        return new Promise((resolve) => held.push(() => resolve(answer())))
      }
      case "conversation.share": {
        sent.push({ method, params })
        if (scenario.refuseShare) {
          return { ok: false, error: { code: scenario.refuseShare, message: "refused" } }
        }
        if (!scenario.holdShare) return share(params)
        return new Promise((resolve) => held.push(() => resolve(share(params))))
      }
      case "conversation.unshare": {
        sent.push({ method, params })
        const { before, stale } = expected(params)
        if (stale) return changed
        if (before) catalogue += 1
        grants = grants.filter((each) => each !== before)
        return {
          ok: true,
          payload: { requestId: params.requestId, applied: before !== undefined },
        }
      }
      case "workspace.publish":
        return { ok: true, payload: { revision: params.revision, applied: true } }
      default:
        unexpected.push(method)
        return {
          ok: false,
          error: { code: "invalid_request", message: "not this check" },
        }
    }
  }

  function route(socket: WebSocketRoute) {
    const nonce = `share-${Math.random().toString(16).slice(2)}`
    let seq = 1
    socket.send(
      JSON.stringify({
        type: "event",
        event: "session.challenge",
        seq: 1,
        stateVersion: 0,
        payload: { minVersion: 1, maxVersion: 1, nonce, expiresAt: 2_000_000_000 },
      }),
    )
    socket.onMessage(async (raw) => {
      let frame: {
        readonly id?: unknown
        readonly method?: unknown
        readonly params?: Record<string, unknown>
      }
      try {
        frame = JSON.parse(String(raw)) as typeof frame
      } catch {
        return
      }
      if (!frame || typeof frame.id !== "string" || typeof frame.method !== "string") {
        return
      }
      if (frame.method === "session.authenticate") {
        socket.send(
          JSON.stringify(
            frame.params?.nonce === nonce
              ? { type: "res", id: frame.id, ok: true, payload: SESSION_READY }
              : {
                  type: "res",
                  id: frame.id,
                  ok: false,
                  error: { code: "unauthorized", message: "nonce" },
                },
          ),
        )
        return
      }
      const result = (await reply(frame.method, frame.params ?? {})) as {
        readonly ok: boolean
        readonly payload?: { readonly subscriptionId?: string }
      }
      socket.send(JSON.stringify({ type: "res", id: frame.id, ...result }))
      if (frame.method === "agents.subscribe" && result.ok) {
        seq += 1
        socket.send(
          JSON.stringify({
            type: "event",
            event: "agents.listed",
            seq,
            stateVersion: 0,
            payload: {
              subscriptionId: result.payload?.subscriptionId,
              catalog: agentsList,
            },
          }),
        )
      }
      if (frame.method === "conversation.subscribeList" && result.ok) {
        seq += 1
        socket.send(
          JSON.stringify({
            type: "event",
            event: "conversation.listed",
            seq,
            stateVersion: 0,
            payload: {
              subscriptionId: result.payload?.subscriptionId,
              replace: true,
              conversations: [LISTED],
              removed: [],
              complete: true,
              serverNowMs: nowMs(),
            },
          }),
        )
      }
    })
  }

  return {
    route,
    sent,
    unexpected,
    release: () => {
      held.splice(0).forEach((answer) => answer())
    },
    holdReads: () => {
      holdingReads = true
    },
    failReads: (on: boolean) => {
      failingReads = on
    },
    changeElsewhere: (params: Record<string, unknown>) =>
      share({ ...params, requestId: "elsewhere" }),
  }
}

async function waitPresent(
  page: Page,
  selector: string,
  abort: AbortSignal,
  ms = 10_000,
) {
  await waitFor(
    async () => (await page.locator(selector).count()) > 0,
    (present) => present,
    AbortSignal.any([abort, AbortSignal.timeout(ms)]),
    `selector ${selector} present`,
  )
}

async function waitDetached(
  page: Page,
  selector: string,
  abort: AbortSignal,
  ms = 10_000,
) {
  await waitFor(
    async () => (await page.locator(selector).count()) === 0,
    (gone) => gone,
    AbortSignal.any([abort, AbortSignal.timeout(ms)]),
    `selector ${selector} detached`,
  )
}

async function waitNoticeText(
  page: Page,
  match: (text: string) => boolean,
  abort: AbortSignal,
  what: string,
) {
  const notice = page.locator(SEL.shareNotice).first()
  await waitFor(
    async () => {
      if ((await notice.count()) === 0) return false
      return match((await notice.textContent()) ?? "")
    },
    (ok) => ok,
    AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
    what,
  )
}

async function openShare(page: Page, abort: AbortSignal) {
  const rowSelector = SEL.sessionListRowFor(CONVERSATION_ID)
  await waitPresent(page, rowSelector, abort, 30_000)
  await page.locator(rowSelector).click({ button: "right" })
  await waitPresent(page, SEL.menu, abort, 10_000)
  await page.locator(SEL.menuItem, { hasText: "Share…" }).click()
  await waitPresent(page, `${SEL.shareDialog}[data-share-state="read"]`, abort, 10_000)
}

async function settled(page: Page, abort: AbortSignal) {
  await waitPresent(page, `${SEL.shareDialog}[data-share-state="read"]`, abort, 10_000)
}

async function heldState(page: Page) {
  return {
    form: await page
      .locator(SEL.shareForm)
      .evaluate((form) =>
        Array.from(form.querySelectorAll("input, button")).every((each) =>
          each.matches(":disabled"),
        ),
      ),
    submit: await page.locator(SEL.shareAction("submit")).isDisabled(),
    revoke: await page.locator(SEL.shareAction("revoke")).first().isDisabled(),
  }
}

async function choose(page: Page, group: string, text: string) {
  await page.locator(`${group} label, ${group} button`, { hasText: text }).first().click()
}

export default story(
  {
    rule: "SHARE-008",
    scenario: "share-dialog-states-focus-and-fit",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window()
    try {
      const browser = baseWindow.page.context().browser()
      assert.ok(browser, "browser handle available")
      const gatewayPageUrl = new URL("/desktop.html", baseWindow.page.url())
      gatewayPageUrl.searchParams.set("gateway", "1")
      gatewayPageUrl.searchParams.set("layout", "columns")

      const runCheck = async (
        scenario: ShareScenario,
        body: (page: Page, gate: ReturnType<typeof scriptedGateway>) => Promise<void>,
        size?: { readonly width: number; readonly height: number },
      ) => {
        const gate = scriptedGateway(scenario, () => world.clock.wallNow())
        const context = await browser.newContext({
          viewport: { width: 1200, height: 900 },
        })
        try {
          const ok = (route: Route) =>
            route.fulfill({ status: 200, contentType: "application/json", body: "{}" })
          await context.route("**/browser/check", ok)
          await context.route("**/browser/login", ok)
          await context.routeWebSocket(/\/browser\/session/, gate.route)
          const page = await context.newPage()
          const pageErrors: string[] = []
          page.on("pageerror", (error) => pageErrors.push(error.message))
          await page.goto(gatewayPageUrl.href, { timeout: 60_000 })
          await openShare(page, abort)
          if (size) await page.setViewportSize(size)
          await body(page, gate)
          const text = await page
            .locator(SEL.shareDialog)
            .innerText()
            .catch(() => "")
          const leaked = WIRE_CODES.filter((code) => text.includes(code))
          assert.deepEqual(leaked, [], `wire codes on page: ${leaked.join(", ")}`)
          assert.deepEqual(gate.unexpected, [], "no unexpected RPC methods")
          assert.deepEqual(pageErrors, [], "no uncaught page errors")
        } finally {
          await context.close()
        }
      }

      await runCheck({}, async (page) => {
        const focusInside = await page.evaluate(
          (selector) =>
            document.querySelector(selector)?.contains(document.activeElement) ?? false,
          SEL.shareDialog,
        )
        assert.equal(focusInside, true)
        const heading = await page.locator(`${SEL.shareDialog} h2`).first().innerText()
        assert.ok(heading.includes(TITLE))
        const row = await page.locator(SEL.shareGrant("device-phone-0001")).innerText()
        assert.match(row, /Drive · Read-only tools(?!,)/)
        assert.equal(await page.locator(SEL.shareDialog).count(), 1)
      })

      await runCheck({ devices: [], grants: [] }, async (page) => {
        await waitPresent(page, SEL.shareEmpty, abort, 10_000)
        const said = await page.locator(SEL.shareEmpty).innerText()
        assert.equal(
          said.replace(/\s+/g, " ").trim(),
          "No linked devices yet. Link a Device",
        )
        const buttons = await page.locator(`${SEL.shareDialog} button`).allInnerTexts()
        assert.equal(
          buttons.filter((each) => each.trim() !== "").join("|"),
          "Link a Device",
        )
        await page.locator(SEL.shareLinkDevice).click()
        assert.equal(await page.locator(SEL.shareDialog).count(), 0)
        await waitPresent(page, SEL.settingsLinkedDevices, abort, 5_000)
      })

      await runCheck({}, async (page, gate) => {
        await choose(page, SEL.shareTargets, "0002")
        await choose(page, SEL.shareRole, "Drive")
        await waitPresent(page, SEL.shareNotes, abort, 10_000)
        const notes = await page.locator(SEL.shareNotes).innerText()
        assert.ok(notes.includes("sandbox"))
        await choose(page, SEL.sharePresets, "No shell")
        assert.equal(await page.locator(SEL.shareHosts).count(), 0)
        await page.locator(SEL.shareAction("submit")).click()
        await waitNoticeText(page, (text) => text === "Shared.", abort, "Shared. notice")
        await settled(page, abort)
        assert.equal(gate.sent.length, 1)
        const share = gate.sent[0]!
        assert.equal(share.method, "conversation.share")
        assert.equal(share.params.conversationId, CONVERSATION_ID)
        assert.deepEqual([...(share.params.capabilities as readonly string[])].sort(), [
          "comment",
          "drive",
          "read",
        ])
        assert.deepEqual(share.params.policy, { preset: "no_shell" })
        assert.equal(typeof share.params.requestId, "string")
        assert.equal(share.params.expectedPolicyRevision, 0)
        const row = await page.locator(SEL.shareGrant("device-tablet-0002")).innerText()
        assert.match(row, /Drive · No shell(?!,)/)
      })

      await runCheck({}, async (page, gate) => {
        await choose(page, SEL.shareTargets, "0002")
        await choose(page, SEL.shareRole, "Drive")
        await choose(page, SEL.sharePresets, "Custom")
        const many = (prefix: string, count: number) =>
          Array.from({ length: count }, (_, index) => `${prefix}${index}`).join(", ")
        await page.locator(SEL.sharePattern("allow")).fill(many("Allowed", 16))
        await page.locator(SEL.sharePattern("deny")).fill(many("Denied", 16))
        assert.equal(await page.locator(SEL.shareAction("submit")).isEnabled(), true)
        assert.equal(gate.sent.length, 0)
      })

      await runCheck({ refuseShare: "share_target_not_paired" }, async (page, gate) => {
        await choose(page, SEL.shareTargets, "0002")
        await page.locator(SEL.shareAction("submit")).click()
        await waitNoticeText(page, (text) => text.length > 0, abort, "refusal notice")
        await settled(page, abort)
        const notice = await page.locator(SEL.shareNotice).innerText()
        assert.ok(notice.includes("no longer linked to you"))
        assert.equal(gate.sent.length, 1)
      })

      await runCheck({ holdShare: true }, async (page, gate) => {
        await choose(page, SEL.shareTargets, "0002")
        gate.holdReads()
        await page.locator(SEL.shareAction("submit")).click()
        await waitPresent(
          page,
          `${SEL.shareDialog}[data-share-state="held"]`,
          abort,
          10_000,
        )
        const whileSending = await heldState(page)
        assert.equal(
          whileSending.form && whileSending.submit && whileSending.revoke,
          true,
        )
        assert.equal(
          await page.locator(SEL.shareReason).getAttribute("data-share-reason"),
          "this-session",
        )
        gate.release()
        await waitNoticeText(page, (text) => text === "Shared.", abort, "Shared. notice")
        const whileReading = await heldState(page)
        assert.equal(
          whileReading.form && whileReading.submit && whileReading.revoke,
          true,
        )
        assert.equal(
          await page.locator(SEL.shareDialog).getAttribute("data-share-state"),
          "held",
        )
        assert.equal(await page.locator(SEL.shareReason).count(), 0)
        gate.release()
        await settled(page, abort)
        const after = await heldState(page)
        assert.equal(after.form || after.submit || after.revoke, false)
        assert.equal(gate.sent.length, 1)
      })

      await runCheck({}, async (page, gate) => {
        const row = SEL.shareGrant("device-phone-0001")
        await page.locator(`${row} ${SEL.shareAction("revoke")}`).click()
        const asked = await page.locator(row).innerText()
        assert.ok(asked.includes("Revoke this device"))
        assert.equal(gate.sent.length, 0)
        await page.locator(`${row} ${SEL.shareAction("confirm-revoke")}`).click()
        await waitDetached(page, SEL.shareGrant("device-phone-0001"), abort, 10_000)
        assert.equal(await page.locator(SEL.shareNotice).innerText(), "No longer shared.")
        assert.equal(gate.sent.length, 1)
        const unshare = gate.sent[0]!
        assert.equal(unshare.method, "conversation.unshare")
        assert.equal(unshare.params.credentialId, "device-phone-0001")
        assert.equal(unshare.params.expectedPolicyRevision, 2)
      })

      await runCheck({}, async (page, gate) => {
        const row = SEL.shareGrant("device-phone-0001")
        await page.locator(`${row} ${SEL.shareAction("change")}`).click()
        await choose(page, SEL.sharePresets, "No shell")
        gate.changeElsewhere({
          credentialId: "device-phone-0001",
          capabilities: ["read", "comment"],
        })
        await page.locator(SEL.shareAction("submit")).click()
        await waitPresent(
          page,
          `${SEL.shareNotice}[data-share-notice="changed"]`,
          abort,
          10_000,
        )
        await settled(page, abort)
        assert.ok(
          (await page.locator(SEL.shareNotice).innerText()).includes(
            "changed since this list was read",
          ),
        )
        assert.equal(
          await page.locator(SEL.shareReason).getAttribute("data-share-reason"),
          "changed",
        )
        assert.equal(await page.locator(SEL.shareAction("submit")).isDisabled(), true)
        assert.ok((await page.locator(row).innerText()).includes("Comment"))
        await page.locator(SEL.shareAction("restart")).click()
        assert.equal(await page.locator(SEL.shareReason).count(), 0)
        assert.equal(
          await page.locator(`${SEL.shareRole} [aria-pressed="true"]`).innerText(),
          "Comment",
        )
        await choose(page, SEL.shareRole, "Read")
        await page.locator(SEL.shareAction("submit")).click()
        await waitNoticeText(page, (text) => text === "Shared.", abort, "Shared. notice")
        await settled(page, abort)
        const after = await page.locator(row).innerText()
        assert.ok(after.includes("Read") && !after.includes("Comment"))
        assert.equal(gate.sent.length, 2)
        assert.equal(gate.sent[0]!.params.expectedPolicyRevision, 2)
        assert.equal(gate.sent[1]!.params.expectedPolicyRevision, 3)
      })

      await runCheck({}, async (page, gate) => {
        const row = SEL.shareGrant("device-phone-0001")
        await page.locator(`${row} ${SEL.shareAction("change")}`).click()
        await choose(page, SEL.shareRole, "Comment")
        gate.failReads(true)
        await page.locator(SEL.shareAction("submit")).click()
        await waitPresent(
          page,
          `${SEL.shareReadFailure}[data-share-read-failure="grants"]`,
          abort,
          10_000,
        )
        assert.equal(
          await page.locator(SEL.shareDialog).getAttribute("data-share-state"),
          "held",
        )
        assert.equal(
          await page.locator(SEL.shareNotice).getAttribute("data-share-notice"),
          "done",
        )
        assert.equal(await page.locator(SEL.shareReason).count(), 0)
        assert.equal(await page.locator(SEL.shareAction("restart")).count(), 0)
        const staleHeld = await heldState(page)
        assert.equal(staleHeld.form && staleHeld.submit && staleHeld.revoke, true)
        assert.equal(
          await page.locator(`${row} ${SEL.shareAction("change")}`).isDisabled(),
          true,
        )
        gate.failReads(false)
        await page.locator(SEL.shareAction("retry")).click()
        await waitDetached(page, SEL.shareReadFailure, abort, 10_000)
        await settled(page, abort)
        assert.equal(
          await page.locator(SEL.shareDialog).getAttribute("data-share-state"),
          "read",
        )
        assert.equal(await page.locator(SEL.shareReason).count(), 0)
        assert.ok((await page.locator(row).innerText()).includes("Comment"))
        assert.equal(gate.sent.length, 1)
      })

      await runCheck({}, async (page) => {
        for (let index = 0; index < 40; index++) {
          await page.keyboard.press("Tab")
          const inside = await page.evaluate(
            (selector) =>
              document.querySelector(selector)?.contains(document.activeElement) ?? false,
            SEL.shareDialog,
          )
          assert.equal(inside, true, `Tab stayed in dialog at step ${index + 1}`)
        }
        await page.keyboard.press("Escape")
        await waitDetached(page, SEL.shareDialog, abort, 5_000)
        await waitFor(
          async () =>
            page.evaluate(
              (id) =>
                document.activeElement?.closest(`[data-session-row="${id}"]`) !== null &&
                document.activeElement !== document.body,
              CONVERSATION_ID,
            ),
          (returned) => returned,
          AbortSignal.any([abort, AbortSignal.timeout(3_000)]),
          "focus returned to session row after Escape",
        )
      })

      await runPinnedFocus(browser, baseWindow.page.url(), abort)

      for (const size of [
        { width: 1200, height: 900 },
        { width: 420, height: 700 },
      ]) {
        await runCheck(
          {},
          async (page) => {
            await choose(page, SEL.shareTargets, "0002")
            await choose(page, SEL.shareRole, "Drive")
            const measured = await page.evaluate((selector) => {
              const panel = document.querySelector(selector)?.getBoundingClientRect()
              return {
                panel: panel
                  ? {
                      left: panel.left,
                      top: panel.top,
                      right: panel.right,
                      bottom: panel.bottom,
                    }
                  : null,
                window: { width: innerWidth, height: innerHeight },
                pageScrolls: document.documentElement.scrollWidth > innerWidth,
              }
            }, SEL.shareDialog)
            assert.ok(measured.panel)
            assert.ok(
              measured.panel.left >= 0 && measured.panel.right <= measured.window.width,
            )
            assert.ok(
              measured.panel.top >= 0 && measured.panel.bottom <= measured.window.height,
            )
            assert.equal(measured.pageScrolls, false)
          },
          size,
        )
      }
    } finally {
      await baseWindow.close()
    }
  },
)

async function runPinnedFocus(browser: Browser, baseUrl: string, abort: AbortSignal) {
  const sampleUrl = new URL("/desktop.html", baseUrl)
  sampleUrl.searchParams.set("layout", "columns")
  const context = await browser.newContext({ viewport: { width: 1200, height: 900 } })
  try {
    const page = await context.newPage()
    const pageErrors: string[] = []
    page.on("pageerror", (error) => pageErrors.push(error.message))
    await page.goto(sampleUrl.href)
    const unpinnedSelector =
      '.workspace-list [data-list-group]:not([data-list-group="pinned"]) [data-session-row]'
    await waitPresent(page, unpinnedSelector, abort, 15_000)
    const row = page.locator(unpinnedSelector).first()
    const id = await row.getAttribute("data-session-row")
    assert.ok(id, "session list row named a session")
    await row.click({ button: "right" })
    await waitPresent(page, SEL.menu, abort, 10_000)
    await page.getByRole("menuitem", { name: "Pin", exact: true }).click()
    await waitFor(
      async () =>
        page.evaluate(
          (sessionId) =>
            document.querySelector(
              `[data-list-group="pinned"] [data-session-row="${CSS.escape(sessionId)}"]`,
            ) !== null &&
            document.querySelectorAll(`[data-session-row="${CSS.escape(sessionId)}"]`)
              .length === 1,
          id,
        ),
      (pinned) => pinned,
      AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
      "session row moved exclusively into pinned group",
    )
    const listRow = page.locator(SEL.sessionListRowFor(id))
    await listRow.click({ button: "right" })
    await waitPresent(page, SEL.menu, abort, 10_000)
    await page.locator(SEL.menuItem, { hasText: "Share…" }).click()
    await waitPresent(page, `${SEL.shareDialog}[data-share-state="read"]`, abort, 10_000)
    for (let index = 0; index < 40; index++) {
      await page.keyboard.press("Tab")
      const inside = await page.evaluate(
        (selector) =>
          document.querySelector(selector)?.contains(document.activeElement) ?? false,
        SEL.shareDialog,
      )
      assert.equal(inside, true, `Tab stayed in dialog at step ${index + 1}`)
    }
    await page.keyboard.press("Escape")
    await waitDetached(page, SEL.shareDialog, abort, 5_000)
    await waitFor(
      async () =>
        page.evaluate((sessionId) => {
          const active = document.activeElement
          return (
            active?.closest(
              `.workspace-list [data-session-row="${CSS.escape(sessionId)}"]`,
            ) !== null && active !== document.body
          )
        }, id),
      (returned) => returned,
      AbortSignal.any([abort, AbortSignal.timeout(3_000)]),
      "focus returned to pinned session row",
    )
    const back = await page.evaluate((sessionId) => {
      const active = document.activeElement
      const selector = `[data-session-row="${CSS.escape(sessionId)}"]`
      return {
        list:
          active?.closest(`.workspace-list [data-list-group="pinned"] ${selector}`) !==
          null,
        sidebarCopy: document.querySelector(`.workspace-sidebar ${selector}`) !== null,
      }
    }, id)
    assert.equal(back.sidebarCopy, false)
    assert.equal(back.list, true)
    assert.deepEqual(pageErrors, [], "no uncaught page errors in pinned focus check")
  } finally {
    await context.close()
  }
}
