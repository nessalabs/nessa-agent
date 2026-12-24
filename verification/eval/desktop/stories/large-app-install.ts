import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import { basename } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { answerSetup } from "../pages/apps.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { openedPackage, sentPackage } from "../../src/client-steps.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const LARGE_PAGE_PATH = "stress-outputs/large-page.html"
const LARGE_PAGE = `<!doctype html><title>Large</title><pre>${"0123456789abcdef\n".repeat(3_700)}</pre>`

function sha256(bytes: string): string {
  return `sha256:${createHash("sha256").update(bytes).digest("hex")}`
}

export default story(
  {
    rule: "LARGEAPP-001",
    scenario: "large-html-page-install-as-app-and-tamper-refusal",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const page = opened.page
    const host = opened.host
    assert.ok(host, "window opened with desktop host")

    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for large app install check",
      "large app check ready",
      abort,
    )

    const beforeView = await client.calls.sessions.get({ conversationId: chatId })
    const seen = new Set(beforeView.messages.map((message) => message.executionId))
    const pageDigest = sha256(LARGE_PAGE)
    const name = basename(LARGE_PAGE_PATH)
    const appId = name.slice(0, name.lastIndexOf("."))

    await agent.queueTurn({
      steps: [
        { do: "write", path: LARGE_PAGE_PATH, text: LARGE_PAGE },
        {
          do: "tool",
          title: "publish_file",
          call: {
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: LARGE_PAGE_PATH },
          },
          save: "published",
        },
        { do: "text", chunks: ["Published: ${published.digest}"] },
        { do: "end" },
      ],
    })

    await page
      .getByRole("textbox", { name: "Message" })
      .first()
      .fill("publish large page")
    await page.getByRole("button", { name: "Send" }).first().click()
    const settled = await waitFor(
      () => client.calls.sessions.get({ conversationId: chatId }),
      (view) =>
        view.messages.some(
          (message) => !seen.has(message.executionId) && message.status === "completed",
        ),
      abort,
      "large page publish turn to settle",
    )
    const turn = settled.messages.find((message) => !seen.has(message.executionId))
    const said = (turn?.parts ?? []).map((part) => part.text ?? "").join("")
    assert.ok(
      said.includes(`Published: ${pageDigest}`),
      `turn quoted ${said.slice(0, 200)}, expected digest ${pageDigest}`,
    )

    await chatRow(page, chatId).first().click()
    await page.locator(FOCUSED_PANE).locator("[data-chat-context-button]").click()
    const outputsRow = page
      .locator("[data-chat-details-card] .chat-context-output")
      .filter({ hasText: name })
      .locator(".chat-context-output-open")
    await waitFor(
      () => outputsRow.count(),
      (count) => count > 0,
      abort,
      `details card Outputs to list ${name}`,
    )
    await outputsRow.click()

    const outputs = page.locator("[data-outputs-view]")
    const fileRow = outputs.locator(`[data-output-row="${name}"]`)
    await waitFor(
      () => fileRow.count(),
      (count) => count > 0,
      abort,
      `Outputs list to show ${name}`,
    )
    await fileRow.click()

    const askedBefore = (await host.asked()).appConfirms.length
    await page.locator('[data-slot="focus-view-menu-trigger"]').click()
    const installItem = page.locator('[data-output-action="installApp"]')
    await waitFor(
      () => installItem.count(),
      (count) => count > 0,
      abort,
      "Outputs menu to offer Install as app",
    )
    await installItem.click()
    await answerSetup(page, abort, appId, true)

    const asks = await waitFor(
      () => host.asked(),
      (current) => current.appConfirms.length > askedBefore,
      abort,
      "Install as app to tell the host what was set up",
    )
    const confirm = asks.appConfirms[askedBefore]
    assert.equal(confirm?.appId, appId, "the host was told the large page appId")

    await page.keyboard.press("Escape")
    await waitFor(
      () => outputs.count(),
      (count) => count === 0,
      abort,
      "Escape to close Outputs view",
    )

    try {
      const read = await waitFor(
        () =>
          openedPackage(client, client.calls.plugins.getPackage({ appId })).catch(
            () => null,
          ),
        (installed) => installed !== null,
        abort,
        `gateway to serve installed app ${appId}`,
      )
      assert.ok(read, "gateway persisted installed large app")
      assert.equal(
        read.review.digest,
        confirm.digest,
        "gateway digest matches host confirm digest",
      )
      assert.ok(
        JSON.stringify(read.package).length > 64 * 1024,
        "installed package exceeds one 64 KiB socket frame",
      )
      const entry = read.package.assets.find(
        (asset) => asset.path === read.review.entrypoint,
      )
      assert.equal(
        Buffer.from(entry?.bytes ?? "", "base64").toString(),
        LARGE_PAGE,
        "installed entrypoint matches published HTML byte-for-byte",
      )

      const swapped = structuredClone(read.package)
      const swappedEntry = swapped.assets.find(
        (asset) => asset.path === read.review.entrypoint,
      )
      assert.ok(swappedEntry, "entrypoint asset present for tamper test")
      const bytes = Buffer.from(swappedEntry.bytes, "base64")
      bytes[bytes.length - 20] ^= 1
      swappedEntry.bytes = bytes.toString("base64")

      await client.calls.plugins.uninstall({ appId }, { requestId: randomUUID() })
      const refused = await client.calls.plugins
        .install(
          {
            transfer: await sentPackage(client, swapped),
            reviewedDigest: read.review.digest,
          },
          { requestId: randomUUID() },
        )
        .then(({ app }) => app)
        .then(
          () => "allowed",
          (error: { code?: string; cause?: { code?: string }; message?: string }) =>
            error.code ?? error.cause?.code ?? String(error.message ?? error),
        )
      assert.equal(
        refused,
        "app_package_invalid",
        "tampered package after review is refused",
      )
      assert.equal(
        (await client.calls.plugins.list()).apps.some((app) => app.appId === appId),
        false,
        "tampered package is not installed",
      )
    } finally {
      await client.calls.plugins
        .uninstall({ appId }, { requestId: randomUUID() })
        .catch(() => undefined)
    }

    assert.deepEqual(opened.errors(), [])
  },
)
