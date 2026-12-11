import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const GATEWAY_ID = "gw-dev-desktop-eval"
const LOCAL_PORT = 48124
const SIDE = ".issues-side"
const SWITCH = ".issues-computer-switch"
const HEAD = ".issues-side-head"
const ROW = ".issues-list-row"
const MAC_TASK = "Tidy the release notes"
const HOST_TASK = "Train the ranking model"

function card(title: string, number: number) {
  return {
    issueId: `iss_${String(number).padStart(32, "0")}`,
    number,
    projectId: "default",
    title,
    descriptionBytes: 0,
    status: "todo",
    priority: "none",
    labels: [],
    external: [],
    createdBy: { kind: "person", id: "owner" },
    createdAt: 1,
    updatedAt: 1,
    version: 1,
    changeSeq: number,
    helpers: [],
    childCount: 0,
    doneChildren: 0,
    helperCount: 0,
    entryCount: 0,
    lastEntryAt: 1,
  }
}

export default story(
  {
    rule: "REMOTEHOST-004",
    scenario: "issues-sidebar-groups-projects-by-computer-and-filters-one",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now: () => world.clock.wallNow(),
      desktopHost: true,
      remotes: [
        { url: new RegExp(`127\\.0\\.0\\.1:${LOCAL_PORT}`), gatewayId: GATEWAY_ID },
      ],
      methods: [
        "server.health",
        "auth.session",
        "workspace.publish",
        "conversation.subscribeList",
        "conversation.unsubscribe",
        "channel.list",
        "mcpServers.list",
        "terminal.list",
        "agents.describe",
        "agents.list",
        "voice.status",
        "share.received",
        "share.candidates",
        "org.linkStatus",
        "budget.list",
        "credential.list",
        "remote.list",
        "remote.credential",
        "issue.subscribe",
        "issue.page",
      ],
      beforeGoto: async (page) => {
        await page.addInitScript(() =>
          window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
        )
        await page.exposeFunction(
          "__NESSA_SSH_HOST",
          (command: string, args: Record<string, unknown>) => {
            if (command === "ssh_forwards_hold") {
              const hosts = Array.isArray(args?.hosts)
                ? (args.hosts as Array<{ gatewayId?: string }>)
                : []
              return hosts.some((each) => each.gatewayId === GATEWAY_ID)
                ? [
                    {
                      forward: "fwd-dev",
                      seq: 1,
                      gatewayId: GATEWAY_ID,
                      sshAlias: "dev-desktop",
                      port: LOCAL_PORT,
                      phase: "connected",
                      generation: 1,
                      fails: 0,
                      detail: "",
                    },
                  ]
                : []
            }
            if (command === "ssh_host_run")
              return {
                ok: true,
                operation: String(args?.action ?? ""),
                host: "",
                hosts: [{ alias: "dev-desktop" }],
              }
            return null
          },
        )
      },
      handle: (method, _params, socket) => {
        const onHost = socket.url().includes(String(LOCAL_PORT))
        if (method === "issue.subscribe")
          return {
            ok: true,
            payload: {
              subscriptionId: onHost ? "2" : "1",
              head: { incarnation: "eval", changeSeq: 1 },
              resumed: false,
            },
          }
        if (method === "issue.page")
          return {
            ok: true,
            payload: {
              issues: [onHost ? card(HOST_TASK, 2) : card(MAC_TASK, 1)],
              complete: true,
            },
          }
        if (method === "remote.list")
          return {
            ok: true,
            payload: {
              items: [
                {
                  id: "remote-dev-1",
                  sshAlias: "dev-desktop",
                  gatewayId: GATEWAY_ID,
                  buildVersion: "0.0.3",
                  localPort: LOCAL_PORT,
                  addedAt: 1,
                },
              ],
            },
          }
        if (method === "remote.credential")
          return { ok: true, payload: { id: "remote-dev-1", credential: "eval-remote" } }
        return undefined
      },
    })

    try {
      const { page } = scripted
      const side = page.locator(SIDE)
      const heads = () => page.locator(HEAD).allInnerTexts()
      await waitFor(
        heads,
        (texts) => texts.some((text) => text.includes("dev-desktop")),
        abort,
        "the SSH host's projects to be headed by its name",
      )
      assert.deepEqual(
        (await heads()).map((text) => text.trim()),
        ["This Mac", "dev-desktop"],
      )
      assert.equal(await side.getByText("Conversations", { exact: true }).count(), 2)
      assert.equal((await page.locator(SWITCH).innerText()).trim(), "All computers")
      const rows = () => page.locator(ROW).allInnerTexts()
      await waitFor(
        rows,
        (texts) => texts.length === 2,
        abort,
        "each computer's task to be listed under All tasks",
      )
      const both = await rows()
      assert.ok(both.some((text) => text.includes(MAC_TASK) && text.includes("This Mac")))
      assert.ok(
        both.some((text) => text.includes(HOST_TASK) && text.includes("dev-desktop")),
      )

      await page.locator(SWITCH).click()
      await page.getByRole("menuitemradio", { name: "dev-desktop" }).click()
      await waitFor(
        heads,
        (texts) => texts.length === 1 && texts[0]?.trim() === "Projects",
        abort,
        "the filter to show only dev-desktop's projects",
      )
      assert.equal(await side.getByText("Conversations", { exact: true }).count(), 1)
      assert.equal((await page.locator(SWITCH).innerText()).trim(), "dev-desktop")
      assert.equal(
        await page.locator(".issues-view[data-scope='all']").getAttribute("aria-label"),
        "Tasks on dev-desktop",
      )
      await waitFor(
        rows,
        (texts) => texts.length === 1,
        abort,
        "the filter to list only dev-desktop's task",
      )
      const one = await rows()
      assert.ok(one[0]?.includes(HOST_TASK))
      assert.ok(!one[0]?.includes("dev-desktop"))

      await page.reload()
      await waitFor(
        () =>
          page
            .locator(SWITCH)
            .innerText()
            .catch(() => ""),
        (text) => text.trim() === "dev-desktop",
        abort,
        "the window to remember the chosen computer",
      )

      await page.locator(SWITCH).click()
      await page.getByRole("menuitemradio", { name: "All computers" }).click()
      await waitFor(
        heads,
        (texts) => texts.length === 2,
        abort,
        "All computers to group the projects again",
      )
      assert.deepEqual(
        (await heads()).map((text) => text.trim()),
        ["This Mac", "dev-desktop"],
      )

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }
    assert.deepEqual(baseWindow.errors(), [])
  },
)
