import assert from "node:assert/strict"
import type { Locator, Page } from "playwright"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  person,
  story,
  waitFor,
  type PersonClient,
} from "../../src/index.ts"
import { setOrgOpenAiKey, withOpenAiProbe } from "../fake-model-probe.ts"
import { settleTurn } from "../group-turns.ts"
import { openTeams, selectTeam } from "../teams-window.ts"

const UI_TIMEOUT_MS = 15_000
const LIST_TIMEOUT_MS = 30_000

const escapeRegex = (value: string) => value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")

async function selectModelInPicker(
  page: Page,
  trigger: Locator,
  displayName: string,
): Promise<void> {
  await trigger.click({ timeout: 10_000 })
  const search = page.locator('[data-slot="model-level-picker-search"] input')
  await search.waitFor({ timeout: 10_000 })
  await search.fill(displayName)
  const choice = page.locator('[data-slot="model-level-picker-row"]').filter({
    has: page
      .locator('[data-slot="model-level-picker-row-label"]')
      .getByText(displayName, { exact: true }),
  })
  assert.equal(await choice.count(), 1, `model picker uniquely offers ${displayName}`)
  await choice.locator('[data-slot="model-level-picker-row-label"]').click({
    timeout: 10_000,
  })
}

async function createTeamProjectInWindow(
  page: Page,
  projectName: string,
  teamName: string,
): Promise<void> {
  const head = page.locator(".workspace-sidebar .workspace-section-head").first()
  await head.hover({ timeout: 10_000 })
  await head.locator(".workspace-section-add").click({ timeout: 10_000 })
  const flow = page.locator(".new-channel")
  await page.locator('.new-channel-field[data-step="name"]').waitFor({ timeout: 10_000 })
  await page.locator('.new-channel-field[data-step="name"]').fill(projectName)
  await page.keyboard.press("Enter")

  await flow.locator('.new-channel-asked[data-step="owner"]').waitFor({ timeout: 10_000 })
  await flow
    .getByRole("radio", { name: new RegExp(`^${escapeRegex(teamName)}`) })
    .click({ timeout: 10_000 })

  const nextAfterOwner = flow.locator(
    '.new-channel-asked[data-step="folder"], .new-channel-asked[data-step="coordinator"]',
  )
  await nextAfterOwner.waitFor({ timeout: 10_000 })
  if ((await nextAfterOwner.getAttribute("data-step")) === "folder") {
    await flow.getByRole("button", { name: "Make one for me" }).click({ timeout: 10_000 })
    await flow
      .locator('.new-channel-asked[data-step="coordinator"]')
      .waitFor({ timeout: 10_000 })
  }
  await flow.locator(".new-channel-placement").focus()
  await page.keyboard.press("Enter")

  await flow
    .locator('.new-channel-asked[data-step="issues"]')
    .waitFor({ timeout: 10_000 })
  await flow.locator(".new-channel-placement:has([data-new-channel-issues])").focus()
  await page.keyboard.press("Enter")

  await flow.locator('.new-channel-asked[data-step="model"]').waitFor({ timeout: 10_000 })
  await page.keyboard.press("Enter")

  await flow.locator('.new-channel-asked[data-step="notes"]').waitFor({ timeout: 10_000 })
  await page.keyboard.press("Enter")

  await flow.getByRole("button", { name: /^Create channel/ }).click({ timeout: 10_000 })
}

async function waitConversationForPrompt(
  client: PersonClient,
  channelId: string,
  userText: string,
  abort: AbortSignal,
): Promise<string> {
  const found = await waitFor(
    async () => {
      const listed = await client.conversation.list({})
      for (const each of listed.conversations) {
        if (each.channelId !== channelId) continue
        const view = await client.conversation.read(each.conversationId).catch(() => null)
        if (view?.messages.some((message) => message.userText === userText)) {
          return each.conversationId
        }
      }
      return undefined
    },
    (id) => id !== undefined,
    AbortSignal.any([abort, AbortSignal.timeout(LIST_TIMEOUT_MS)]),
    `conversation containing ${JSON.stringify(userText)} in ${channelId}`,
  )
  assert.ok(found)
  return found
}

export default story(
  {
    rule: "TPROF-008",
    scenario: "team-chat-profile-picker-in-window",
    needs: ["world.local", "people.window", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: {
        owner: person({ role: "owner" }),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    await withOpenAiProbe(world, async () => {
      const admin = await people.owner.client()
      const base = `tcp-${seed}`

      const agentInfo = (await admin.agents.list()).agents.find(
        (each) => each.agent === agents.codex.kind,
      )
      assert.ok(agentInfo?.defaultModel, "gateway offers codex with a default model")
      const model = agentInfo.defaultModel
      const modelOption = agentInfo.models.find((each) => each.modelId === model)
      assert.ok(modelOption?.displayName, `catalog lists display name for ${model}`)

      const listed = await admin.groups.list()
      const root = listed.groups.find((each) => each.parentId === null)
      assert.ok(root, "organization has a root group")
      await setOrgOpenAiKey(admin, root.id, `${base}-payer`)
      const teamName = `${base} team`
      const team = await admin.groups.create(
        (await admin.groups.list()).revision,
        root.id,
        teamName,
      )

      const window = await people.owner.window("chromium")
      const { page } = window
      try {
        await advancedMode(page, abort)
        await openTeams(page, abort)
        await selectTeam(page, teamName)

        await page.getByRole("button", { name: "Add people" }).click({ timeout: 10_000 })
        const adding = page.getByRole("dialog", { name: `Add people to ${teamName}` })
        await adding.waitFor({ timeout: 10_000 })
        await adding
          .getByRole("checkbox", { name: /\(you\)$/ })
          .check({ timeout: 10_000 })
        await adding.getByRole("button", { name: "Add", exact: true }).click()
        await adding.waitFor({ state: "detached", timeout: 10_000 })

        const firstName = `${base} first`
        await page.getByRole("button", { name: "Add profile" }).click({ timeout: 10_000 })
        const sheet = page.getByRole("dialog", { name: "New profile" })
        await sheet.waitFor({ timeout: 10_000 })
        await sheet.getByRole("textbox", { name: "Profile name" }).fill(firstName)
        await selectModelInPicker(
          page,
          sheet.locator(".teams-profile-model"),
          modelOption.displayName,
        )
        await sheet.getByRole("button", { name: "Save", exact: true }).click()
        await sheet.waitFor({ state: "detached", timeout: 10_000 })

        const first = await waitFor(
          async () =>
            (await admin.team.profiles(team.groupId)).profiles.find(
              (each) => each.name === firstName,
            ),
          (found) => found !== undefined,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          `profile ${firstName} to appear in team.profiles`,
        )
        assert.ok(first)
        assert.equal(first.agent, agents.codex.kind)
        assert.equal(first.model, model)
        await page
          .locator(`[data-profile-row="${first.profileId}"]`)
          .waitFor({ timeout: 10_000 })

        await closeSettings(page, abort)

        const projectName = `${base} project`
        await createTeamProjectInWindow(page, projectName, teamName)
        const channel = await waitFor(
          async () =>
            (await admin.channels.list()).channels.find(
              (each) => each.name === projectName,
            ),
          (found) => found !== undefined,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          `team project ${projectName} in channels.list`,
        )
        assert.ok(channel)

        const boundTo = async (conversationId: string) =>
          (await admin.team.profilesFor({ conversationId })).conversationProfileId
        const home = () =>
          page.locator("[data-pane-key][data-pane-focused] .workspace-pane-home")
        const field = () => home().locator('textarea[aria-label="Message"]')
        const sendButton = () => home().getByRole("button", { name: "Send" })
        const chip = () =>
          page.locator("[data-pane-key][data-pane-focused] [data-profile-picker]")

        await field().waitFor({ timeout: UI_TIMEOUT_MS })
        await waitFor(
          async () =>
            (await chip().count()) > 0 ? await chip().getAttribute("aria-label") : null,
          (label) => label === `Profile: ${firstName}`,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          `profile chip to preselect ${firstName}`,
        )

        const onePrompt = `one profile ${seed}`
        await agents.codex.queueTurn({
          steps: [{ do: "text", chunks: [`answered one ${seed}`] }, { do: "end" }],
        })
        await field().fill(onePrompt)
        await sendButton().click({ timeout: 10_000 })
        const oneId = await waitConversationForPrompt(
          admin,
          channel.channelId,
          onePrompt,
          abort,
        )
        assert.equal(
          await settleTurn(admin, oneId, onePrompt, abort),
          "completed",
          "first team chat turn completes",
        )
        assert.equal(
          await boundTo(oneId),
          first.profileId,
          "team chat with one profile runs bound to it",
        )

        await page.keyboard.press("ControlOrMeta+KeyN")
        await field().waitFor({ timeout: UI_TIMEOUT_MS })
        await chip().waitFor({ timeout: 10_000 })
        await waitFor(
          async () =>
            (await chip().count()) > 0 ? await chip().getAttribute("aria-label") : null,
          (label) => label === `Profile: ${firstName}`,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          `draft profile chip to preselect ${firstName} before race`,
        )

        let secondId: string | undefined
        let racedId: string | undefined
        let raceError: unknown
        const secondName = `${base} second`
        const hookName = `__nessaEvalProfileChoice${seed}`
        await page.exposeFunction(hookName, async (conversationId: string) => {
          try {
            const { revision } = await admin.team.profiles(team.groupId)
            const created = await admin.team.saveProfile(revision, {
              ownerId: team.groupId,
              name: secondName,
              agent: first.agent,
              model: first.model,
            })
            secondId = created.profileId
            const choice = await admin.team.setProfile(conversationId, created.profileId)
            if (choice.applied) racedId = conversationId
          } catch (error) {
            raceError = error
          }
        })

        const restore = await page.evaluateHandle((place: string) => {
          const originalSend = WebSocket.prototype.send
          const restoreSend = () => {
            WebSocket.prototype.send = originalSend
          }
          WebSocket.prototype.send = function (
            this: WebSocket,
            data: string | ArrayBufferLike | Blob | ArrayBufferView,
          ) {
            let frame:
              { method?: string; params?: { conversationId?: string } } | undefined
            try {
              frame = JSON.parse(String(data)) as {
                method?: string
                params?: { conversationId?: string }
              }
            } catch {
              return originalSend.call(this, data)
            }
            if (frame?.method !== "conversation.setProfile") {
              return originalSend.call(this, data)
            }
            restoreSend()
            const hook = (
              globalThis as unknown as Record<string, (id: string) => Promise<void>>
            )[place]
            const conversationId = frame.params?.conversationId ?? ""
            void hook?.(conversationId).then(() => originalSend.call(this, data))
          }
          return restoreSend
        }, hookName)

        const stalePrompt = `cached default ${seed}`
        let staleId: string
        try {
          await agents.codex.queueTurn({
            steps: [{ do: "text", chunks: [`answered stale ${seed}`] }, { do: "end" }],
          })
          await field().fill(stalePrompt)
          await sendButton().click({ timeout: 10_000 })
          staleId = await waitConversationForPrompt(
            admin,
            channel.channelId,
            stalePrompt,
            abort,
          )
          await waitFor(
            async () => racedId === staleId,
            (matched) => matched,
            AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
            "other client to bind the draft before its default reached the gateway",
          )
        } finally {
          await restore.evaluate((fn) => fn())
          await restore.dispose()
        }

        assert.equal(
          raceError,
          undefined,
          `other client race failed: ${String(raceError)}`,
        )
        assert.ok(secondId, "second profile was created during race")
        assert.equal(
          await settleTurn(admin, staleId, stalePrompt, abort),
          "completed",
          "raced turn completes",
        )
        assert.equal(
          await boundTo(staleId),
          secondId,
          "Send with a stale default keeps the other client's profile",
        )
        await waitFor(
          async () =>
            (await chip().count()) > 0 ? await chip().getAttribute("aria-label") : null,
          (label) => label === `Profile: ${secondName}`,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "composer chip to show the profile kept by the gateway",
        )

        await page.keyboard.press("ControlOrMeta+KeyN")
        await field().waitFor({ timeout: UI_TIMEOUT_MS })
        await chip().waitFor({ timeout: 10_000 })
        await waitFor(
          async () =>
            (await chip().count()) > 0
              ? (await chip().getAttribute("data-unchosen")) !== null
              : false,
          (unchosen) => unchosen,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "new team chat with two profiles to start unchosen",
        )

        const twoPrompt = `two profiles ${seed}`
        await field().fill(twoPrompt)
        await sendButton().click({ timeout: 10_000 })
        const choice = page.locator(`[data-profile="${secondId}"]`)
        await choice.waitFor({ timeout: 10_000 })
        assert.equal(
          await field().inputValue(),
          twoPrompt,
          "Send with no profile keeps the draft message",
        )

        await agents.codex.queueTurn({
          steps: [{ do: "text", chunks: [`answered two ${seed}`] }, { do: "end" }],
        })
        await choice.click({ timeout: 10_000 })
        const twoId = await waitConversationForPrompt(
          admin,
          channel.channelId,
          twoPrompt,
          abort,
        )
        assert.equal(
          await settleTurn(admin, twoId, twoPrompt, abort),
          "completed",
          "turn sent after picking profile completes",
        )
        assert.equal(
          await boundTo(twoId),
          secondId,
          "team chat runs bound to the profile picked on Send",
        )
      } finally {
        await window.close()
      }
    })
  },
)
