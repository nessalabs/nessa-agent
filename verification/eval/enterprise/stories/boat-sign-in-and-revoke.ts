import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import {
  closeSettings,
  gateway,
  mock,
  openSettingsTab,
  person,
  story,
  waitFor,
} from "../../src/index.ts"
import { FAKE_BOAT_LOGIN, startFakeBoat } from "../fake-boat.ts"
import { replyTurn } from "../group-turns.ts"
import { newChat } from "../../src/client-steps.ts"

const UI_TIMEOUT_MS = 30_000

export default story(
  {
    rule: "BSBX-014",
    scenario: "boat-sign-in-refresh-and-revoke",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    const dir = mkdtempSync(join(tmpdir(), "nessa-eval-boat-"))
    try {
      const boat = await startFakeBoat({
        expiresIn: 60,
        wallNow: () => world.clock.wallNow(),
      })
      try {
        const appFile = boat.app(join(dir, "boat-app.json"))
        await world.server.restart({ env: { NESSA_BOAT_APP: appFile } })
        const owner = await people.owner.client()
        const vault = await owner.calls.account.getVaultStatus()
        const passphrase = "eval-boat-vault-passphrase"
        if (vault.state === "unconfigured") {
          await owner.calls.account.createVault({ passphrase })
        } else if (vault.state === "locked") {
          await owner.calls.account.unlockVault({ passphrase })
        }

        const window = await people.owner.window()
        try {
          const page = window.page
          await page.evaluate(() => {
            Reflect.set(globalThis, "open", () => null)
          })
          const row = page.locator("[data-boat-state]")
          const state = async () =>
            (await row.count()) > 0 ? row.getAttribute("data-boat-state") : null

          await openSettingsTab(page, abort, "Connections", "Accounts")
          await waitFor(
            async () => (await state()) === "disconnected",
            (ready) => ready,
            AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
            "Boat row to show disconnected before sign-in",
          )

          boat.deny()
          await row.getByRole("button", { name: "Sign in with Boat" }).click()
          const deniedUrl = await waitFor(
            async () => (await owner.calls.machines.getBoatStatus()).signIn?.url,
            (url) => typeof url === "string" && url.length > 0,
            AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
            "Boat sign-in URL to appear for cancel check",
          )
          assert.ok(deniedUrl)
          await fetch(deniedUrl).catch(() => {})
          await waitFor(
            async () =>
              (await state()) === "disconnected" &&
              (await row.getAttribute("data-boat-sign-in")) === null,
            (ready) => ready,
            AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
            "Boat row to stay disconnected after user cancels",
          )

          await row.getByRole("button", { name: "Sign in with Boat" }).click()
          const approvedUrl = await waitFor(
            async () => (await owner.calls.machines.getBoatStatus()).signIn?.url,
            (url) => typeof url === "string" && url.length > 0,
            AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
            "Boat sign-in URL to appear for approval",
          )
          assert.ok(approvedUrl)
          await fetch(approvedUrl).catch(() => {})
          await waitFor(
            async () => (await state()) === "connected",
            (connected) => connected,
            AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
            "Boat row to reach connected after approval",
          )
          await closeSettings(page, abort)

          const made = boat.nessa()
          assert.equal(boat.calls.createEnvironment, 1)
          assert.equal(boat.calls.updateEnvironment, 1)
          assert.ok(made?.passAgentsCredentials)
          assert.equal(made?.passGithub, false)
          assert.equal(made?.passSecrets, false)

          const asked = boat.lastAuthorize() ?? {}
          assert.equal(asked.code_challenge_method, "S256")
          assert.ok(asked.code_challenge)
          assert.ok(
            String(asked.scope ?? "")
              .split(" ")
              .includes("account.read"),
          )

          const renewedBefore = boat.calls.refresh
          for (let read = 0; read < 2; read += 1) {
            const status = await owner.calls.machines.getBoatStatus()
            assert.equal(status.state, "connected")
            assert.equal(status.via, "signIn")
            assert.equal(status.login, FAKE_BOAT_LOGIN)
          }
          assert.ok(
            boat.calls.refresh >= renewedBefore + 2,
            "reads of a short-lived Boat token renew it",
          )

          const pageHtml = await page.content()
          for (const token of boat.issued) {
            assert.equal(
              pageHtml.includes(token),
              false,
              "no Boat token leaks into the page DOM",
            )
          }

          await openSettingsTab(page, abort, "Connections", "Accounts")
          await row.getByRole("button", { name: "Disconnect" }).click()
          await waitFor(
            async () => (await state()) === "disconnected",
            (done) => done,
            AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
            "Boat row to reach disconnected after Disconnect",
          )
          await closeSettings(page, abort)

          assert.ok(boat.calls.revoke >= 1, "Disconnect revokes refresh token")
          assert.equal(boat.live(), 0, "Disconnect leaves zero live refresh tokens")

          const approve = async () => {
            const started = await owner.calls.machines.signInBoat()
            const url = started.signIn?.url
            if (!url) return started
            await fetch(url).catch(() => {})
            return waitFor(
              async () => owner.calls.machines.getBoatStatus(),
              (status) => status.signIn?.state !== "waiting",
              AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
              "Boat sign-in attempt to settle",
            )
          }

          const countsBefore = {
            create: boat.calls.createEnvironment,
            update: boat.calls.updateEnvironment,
          }
          boat.environment({ passGithub: true })
          const refused = await approve()
          assert.equal(refused.state, "disconnected")
          assert.equal(refused.signIn?.cause, "boat_environment_blocks_credentials")
          assert.equal(boat.nessa()?.passGithub, true)
          assert.equal(boat.live(), 0)

          boat.environment({})
          const kept = await approve()
          assert.equal(kept.state, "connected")
          assert.equal(kept.login, FAKE_BOAT_LOGIN)
          assert.equal(boat.calls.createEnvironment, countsBefore.create)
          assert.equal(boat.calls.updateEnvironment, countsBefore.update)

          const finalDisconnect = await owner.calls.machines.disconnectBoat()
          assert.equal(finalDisconnect.state, "disconnected")
          assert.equal(boat.live(), 0)

          const conversationId = randomUUID()
          await newChat(owner, {
            conversationId,
            agent: agents.codex.kind,
          })
          await replyTurn({
            client: owner,
            agent: agents.codex,
            conversationId,
            prompt: `boat sign-in check ${seed}`,
            reply: `boat reply ${seed}`,
            abort,
          })
        } finally {
          await window.close()
        }
      } finally {
        await boat.close()
      }
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  },
)
