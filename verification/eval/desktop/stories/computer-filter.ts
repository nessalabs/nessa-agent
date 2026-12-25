import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const GATEWAY_ID = "gw-dev-desktop-eval"
const LOCAL_PORT = 48124
const SIDE = ".issues-side"
const SWITCH = ".issues-computer-switch"
const HEAD = ".issues-side-head[data-computer]"
const ROW = ".issues-list-row"
const MAC_TASK = "Tidy the release notes"
const HOST_TASK = "Train the ranking model"
const MAC_PROJECT = "Website"
const HOST_PROJECT = "Ranking"

function project(name: string, projectId: string) {
  return {
    owner: { kind: "person", id: "owner" },
    projectId,
    name,
    folder: `/tmp/${projectId}`,
    folderMade: true,
    agent: "claude",
    model: "claude-sonnet-5",
    approvalMode: "ask",
    notes: "",
    createdAtMs: 1,
    coordinatorSessionId: null,
    coordinatorOn: false,
    place: { revision: 0, homeBox: null, twins: [] },
    twinOf: null,
  }
}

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
    createdAtMs: 1,
    updatedAtMs: 1,
    revision: 1,
    changeSeq: number,
    helpers: [],
    childCount: 0,
    doneChildren: 0,
    helperCount: 0,
    entryCount: 0,
    lastEntryAtMs: 1,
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
        "gateway.getHealth",
        "connection.get",
        "window.publish",
        "sessions.followList",
        "projects.list",
        "mcpServers.list",
        "terminals.list",
        "agents.listDetails",
        "agents.list",
        "voice.getStatus",
        "shares.listReceived",
        "shares.getCandidates",
        "organization.getLink",
        "budgets.list",
        "credentials.list",
        "remoteGateways.list",
        "remoteGateways.getCredential",
        "issues.follow",
        "follows.stop",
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
                      forward: 1,
                      seq: 1,
                      gatewayId: GATEWAY_ID,
                      sshAlias: "dev-desktop",
                      port: LOCAL_PORT,
                      phase: "up",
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
      handle: (method, params, socket, tell) => {
        const onHost = socket.url().includes(String(LOCAL_PORT))
        if (method === "projects.list") {
          const listed = onHost
            ? project(HOST_PROJECT, "ch_hosteval22")
            : project(MAC_PROJECT, "ch_maceval222")
          return { ok: true, payload: { items: [listed], complete: true } }
        }
        if (method === "issues.follow") {
          const { followId } = params
          const issue = onHost ? card(HOST_TASK, 2) : card(MAC_TASK, 1)
          tell("follows.changed", {
            followId,
            place: "eval.1",
            whole: true,
            change: { issue },
          })
          return { ok: true, payload: {} }
        }
        if (method === "follows.stop") return { ok: true, payload: {} }
        if (method === "remoteGateways.list")
          return {
            ok: true,
            payload: {
              items: [
                {
                  remoteGatewayId: "remote-dev-1",
                  sshAlias: "dev-desktop",
                  gatewayId: GATEWAY_ID,
                  buildVersion: "0.0.3",
                  localPort: LOCAL_PORT,
                  addedAtSeconds: 1,
                },
              ],
            },
          }
        if (method === "remoteGateways.getCredential")
          return {
            ok: true,
            payload: { remoteGatewayId: "remote-dev-1", credential: "eval-remote" },
          }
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
      assert.equal(await side.getByText(MAC_PROJECT, { exact: true }).count(), 1)
      assert.equal(await side.getByText(HOST_PROJECT, { exact: true }).count(), 1)
      assert.equal(await side.getByText("No project", { exact: true }).count(), 0)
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
      assert.equal(await side.getByText(MAC_PROJECT, { exact: true }).count(), 0)
      assert.equal(await side.getByText(HOST_PROJECT, { exact: true }).count(), 1)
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
