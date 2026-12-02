import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import catalog from "../../../../crates/nessa-sdk/data/models.json" with { type: "json" }
import { checkVoiceReceipts, voiceAuditFiles } from "../lib/voice-fixture-evidence.mjs"
import { css, keys } from "../lib/selectors.mjs"
import { gatewayHost } from "../lib/fake-host.mjs"
import { join } from "node:path"
import { openAccounts } from "../lib/settings-pages.mjs"
import { openStressConversation, selectStressModel } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { readFileSync } from "node:fs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { setTimeout as sleep } from "node:timers/promises"
import { unlockRequestedVault, unlockVault } from "../lib/vault.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  INSTANCE,
  closeSettings,
  dock,
  ended,
  expectShown,
  prompt,
  seenTurns,
  settled,
  titleOf,
  turnOrigins,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "voices",
  default: 1,
  what: "voice calls through a fake realtime provider: a key saved in Settings, Talk, spoken words sent tidied and the reply handed back, the microphone muted, a turn stopped by voice, and away from the window the floating pill: its mute and speaker switches, gone when the window is back in front, and End on it",
  shuffled: 600,
}

/**
 * voice: Talk while Nessa is locked offers Unlock beside the notice
 * and then starts the call; with no key saved it fails with
 * an Add key button beside
 * the notice; the key is saved through its dialog (Settings
 * then says it is saved, with no key field), against a fake
 * realtime provider on this machine: the key
 * is never logged or audited, only the gateway asks the
 * provider for a call. Talk opens a call on the composer
 * (a glow on its edge, "Listening", and the speaker, microphone
 * and End call buttons); the chat so far is handed to the voice; the
 * person's spoken words, fillers and a repeated word dropped,
 * are sent as their message and answered, and the reply is
 * handed back to the voice to talk about; muting the
 * microphone clears what it half heard; a stop the person
 * talked over (its response cancelled) stops nothing; a
 * follow-up said while the agent works is sent queued, and
 * asked to, the voice stops the running turn; once the agent
 * stops work the voice is told what it said once and the
 * call listens again; words said or heard stay on one
 * line that keeps its newest words; with another chat opened in the
 * call's pane the call goes on, its pill shows over the
 * front window, what is said still reaches the agent and
 * the reply the voice, a stop said there stops the agent's
 * turn, and the chat's name on the pill
 * brings the chat back and puts the pill away; Talk in
 * another chat asks before it ends the open call, Cancel
 * leaves it and Talk here moves it; a call that drops
 * with its chat in no pane is said in the window; Pause on
 * the pill hangs up with the provider and keeps the pill,
 * saying Paused, with Resume in the composer too, and Resume
 * opens one new provider call handed what was said before;
 * Pause and Resume in the composer do the same; End call
 * closes the call and Talk is back; a new chat's home offers
 * Talk, the first thing said there starts the chat, its
 * reply is handed to the voice, and the call goes on in it
 */
export default async function voiceStep(run, step, failures) {
  const realtime = run.stack.realtime
  if (!realtime) {
    failures.push("the stack was started without the fake realtime provider")
    return
  }
  const auditFiles = () => voiceAuditFiles(run.stack.gateway.directory, INSTANCE)
  const priorRecords = new Set(auditFiles())
  const priorEvents = realtime.received.length
  const priorMints = realtime.minted.length
  const priorMessages = realtime.told().length
  const messages = () => realtime.told().slice(priorMessages)
  const shot = (name) =>
    run.evidence
      ? run.page
          .screenshot({ path: join(run.evidence, `voice-${name}.png`) })
          .catch(() => {})
      : undefined
  const row = run.page.locator('[data-setting="voice"]')
  const pane = dock(run.page)
  const talk = pane.getByRole("button", { name: "Talk", exact: true })
  const asked = run.page.locator('[data-voice-key="dialog"]')
  const tab = pane.locator(".voice-tab")
  const phase = () =>
    run.page
      .locator(".voice-dock")
      .getAttribute("data-phase", { timeout: 1_000 })
      .catch(() => null)
  const before = realtime.calls()
  await run.exclusive(async () => {
    // With no key saved, Talk asks for the key straight away: no call is
    // shown first and then taken back (the window asked the gateway
    // before Talk was pressed). Any call UI that appears, even for a
    // frame, is caught by a watcher set before the press.
    await run.page.evaluate(() => {
      window.__voiceShown = false
      window.__voiceWatch?.disconnect()
      window.__voiceWatch = new MutationObserver(() => {
        if (document.querySelector(".voice-dock")) window.__voiceShown = true
      })
      window.__voiceWatch.observe(document.body, { childList: true, subtree: true })
    })
    await talk.click({ timeout: 10_000 })
    // A locked Nessa (after a restart) cannot say whether a key is saved,
    // so the call is tried, refused, and offers Unlock in place; unlocked,
    // Talk goes on as first asked, and asks for the key.
    const unlock = run.page.locator('.voice-dock [data-voice-fix="unlock"]')
    await Promise.race([
      asked.waitFor({ timeout: 15_000 }),
      unlock.waitFor({ timeout: 15_000 }),
    ]).catch(() => {})
    if (await unlock.isVisible()) {
      await shot("locked")
      await unlock.click()
      await run.page.locator('[data-vault-dialog="unlock"]').waitFor({ timeout: 10_000 })
      await unlockVault(run.page)
      await run.page.evaluate(() => (window.__voiceShown = false))
    }
    if (
      !(await asked.waitFor({ timeout: 15_000 }).then(
        () => true,
        () => false,
      ))
    ) {
      failures.push("Talk with no key saved does not ask for the key")
      return
    }
    if (await run.page.evaluate(() => window.__voiceShown))
      failures.push("Talk with no key saved showed a call before asking for the key")
    if (realtime.calls() !== before)
      failures.push("Talk with no key saved opened a call before the key was saved")
    // The dialog says why it asks, and that saving starts the call.
    const said = (await asked.textContent()) ?? ""
    if (!/OpenAI/.test(said) || !/Save and talk/.test(said))
      failures.push(`the key dialog does not ask for the key to talk: "${said}"`)
    await shot("key-asked")
    await asked.locator('[data-voice-key="input"]').fill(realtime.key)
    await asked.locator('[data-voice-key="save"]').click()
    const unlocking = run.page.locator('[data-vault-dialog="unlock"]')
    await waitFor(
      async () => (await unlocking.isVisible()) || !(await asked.isVisible()),
      15_000,
    )
    await unlockVault(run.page)
    if (
      !(await asked.waitFor({ state: "hidden", timeout: 15_000 }).then(
        () => true,
        () => false,
      ))
    )
      failures.push("the key dialog stayed open after Save and talk")
    await run.page.evaluate(() => window.__voiceWatch?.disconnect())
    // Saving the key started the call it was asked for.
    if (
      !(await waitFor(
        async () => realtime.open() && (await phase()) === "listening",
        15_000,
      ))
    )
      failures.push(`Save and talk did not open a call (phase ${await phase()})`)
    if (realtime.calls() !== before + 1)
      failures.push(`Save and talk opened ${realtime.calls() - before} calls, not one`)
    // Settings says the key is saved, in one word, with no field to type in.
    await openAccounts(run.page)
    const saved = await run.page
      .locator('[data-setting="voice"][data-voice-key="saved"]')
      .waitFor({ timeout: 15_000 })
      .then(() => true)
      .catch(() => false)
    if (!saved) failures.push("the voice row does not say the key is saved")
    else await shot("key-saved")
    if ((await row.locator("input").count()) !== 0)
      failures.push("the voice row shows a key field instead of one button")
    await closeSettings(run.page)
  })
  if (failures.length) return
  if (!(await run.client.voice.status()).keySaved)
    failures.push("the gateway does not report the voice key saved")
  if (!(await waitFor(async () => (await phase()) === "listening", 10_000))) {
    failures.push(`the call is ${await phase()} after Settings closed, not listening`)
    return
  }
  // The call is a tab on the composer and a light behind it: the composer
  // keeps its own controls, with the voice button only pressed.
  const glow = run.page.locator(".workspace-dock .voice-glow")
  if ((await glow.count()) !== 1)
    failures.push("the call shows no light behind the composer")
  else {
    const agent = await run.page.locator(".voice-dock").getAttribute("data-agent")
    if (!agent || agent === "none")
      failures.push("the call's light does not take the chat's agent's colour")
    // Behind, not over: the light is under the composer's card.
    const behind = await glow.evaluate(
      (light) => Number.parseInt(getComputedStyle(light).zIndex, 10) < 0,
    )
    if (!behind) failures.push("the call's light is drawn over the composer")
    // Lit is read off the screen: the strip of page beside the card looks
    // different with the light than with it taken away, and the same twice
    // without it, so nothing else there is moving.
    const lit = await waitFor(async () => {
      const card = await pane.locator("form.desktop-composer").boundingBox()
      if (!card) return false
      const clip = {
        x: Math.max(0, Math.round(card.x) - 12),
        y: Math.round(card.y + card.height / 2) - 10,
        width: 8,
        height: 20,
      }
      const hide = await run.page.addStyleTag({
        content: ".voice-glow { visibility: hidden !important; }",
      })
      const without = await run.page.screenshot({ clip })
      const again = await run.page.screenshot({ clip })
      await hide.evaluate((style) => style.remove())
      const withGlow = await run.page.screenshot({ clip })
      return without.equals(again) && !withGlow.equals(without)
    }, 5_000)
    if (!lit) failures.push("the call's light lights nothing beside the composer")
  }
  if ((await run.page.locator(".voice-orb, .voice-rim").count()) > 0)
    failures.push("the call still shows the orb or the composer's rim")
  for (const name of ["Mute voice", "Mute microphone", "Pause call", "End call"])
    if (!(await tab.getByRole("button", { name, exact: true }).isVisible()))
      failures.push(`the call's tab shows no ${name} button`)
  const composerForm = pane.locator("form.desktop-composer")
  if (
    (await composerForm.getByRole("button", { name: "End call", exact: true }).count()) >
    0
  )
    failures.push("the composer still holds the call's switches")
  if ((await talk.count()) > 0) failures.push("Talk is still offered during the call")
  if (
    (await composerForm.locator('.desktop-voice-start[aria-pressed="true"]').count()) !==
    1
  )
    failures.push("the composer's voice button is not shown pressed during the call")
  await expectShown(run.page, "Listening", failures)
  // The tab sits on the composer: its foot meets the card's top edge, and
  // it is narrower than the card by the card's corners.
  const fit = await tab.evaluate((element) => {
    const card = element
      .closest(".workspace-dock")
      ?.querySelector("form.desktop-composer")
      ?.getBoundingClientRect()
    const box = element.getBoundingClientRect()
    return card
      ? {
          gap: Math.round(card.top - box.bottom),
          inside: box.left > card.left && box.right < card.right,
          width: box.width,
        }
      : null
  })
  if (!fit) failures.push("the call's tab has no composer under it")
  else {
    if (Math.abs(fit.gap) > 2)
      failures.push(`the call's tab stands ${fit.gap}px off the composer`)
    if (!fit.inside) failures.push("the call's tab is wider than the composer")
  }
  await shot("listening")
  // The gateway asked for the call as the coordinator, with both tools.
  const session = realtime.minted[priorMints]?.session
  const tools = (session?.tools ?? []).map((tool) => tool.name).sort()
  if (JSON.stringify(tools) !== JSON.stringify(["send_to_agent", "stop_agent"]))
    failures.push(`the call was minted with tools ${JSON.stringify(tools)}`)
  if (!/never do the work/i.test(session?.instructions ?? ""))
    failures.push("the call was not told it only coordinates")
  if (
    (run.sent.get(run.main.id) ?? 0) > 0 &&
    !(await waitFor(
      () => messages().some((text) => text.startsWith("Chat so far:\n")),
      5_000,
    ))
  )
    failures.push("the voice was not handed the chat so far")

  // Said with a filler and a word twice: sent as the person said it, tidied.
  const text = prompt(run, `Please ${STRESS.reply}`, step, " voice")
  const seen = await seenTurns(run, run.main.id)
  const priorOutputs = realtime.outputs().length
  realtime.say(`Um, please ${STRESS.reply} reply r${step.index} voice s${run.knobs.seed}`)
  run.sent.set(run.main.id, (run.sent.get(run.main.id) ?? 0) + 1)
  const { turn: spoken } = await settled(
    run,
    run.main.id,
    seen,
    text,
    "completed",
    failures,
  )
  // Said aloud through the voice panel: the turn's origin says both.
  if (spoken) {
    const origin = turnOrigins(run).find(
      (record) => record.target?.executionId === spoken.executionId,
    )
    if (origin?.sentFrom?.spoken !== true || origin?.sentFrom?.client !== "nessa-panel")
      failures.push(`the spoken turn's origin record is ${JSON.stringify(origin)}`)
  }
  await expectShown(run.page, `${SAYS.echo}${text}`, failures)
  const handed = await waitFor(
    () => messages().includes(`Agent reply:\n${SAYS.echo}${text}`),
    15_000,
  )
  if (!handed) failures.push("the agent's reply was not handed to the voice")
  const outputs = realtime.outputs().slice(priorOutputs)
  if (!outputs.includes("sent"))
    failures.push(`send_to_agent answered ${JSON.stringify(outputs)}`)
  // The voice's spoken line is the bubble's while it speaks; then it listens.
  if (!(await waitFor(async () => (await phase()) === "listening", 10_000)))
    failures.push(`the call is ${await phase()} after the voice answered, not listening`)
  await shot("answered")

  // The tab holds what was said, a few lines at a time, and never changes
  // width; opened, the same tab is taller and holds the whole call.
  const words = tab.locator(".voice-tab-words")
  const measure = () =>
    tab.evaluate((element) => ({
      width: element.getBoundingClientRect().width,
      words:
        element.querySelector(".voice-tab-words")?.getBoundingClientRect().height ?? 0,
      lines: element.querySelectorAll(".voice-tab-line").length,
    }))
  if (
    !(await waitFor(
      async () =>
        /voice/.test(
          (await words
            .locator('.voice-tab-line[data-who="person"]')
            .last()
            .textContent()
            .catch(() => "")) ?? "",
        ),
      10_000,
    ))
  )
    failures.push("the call's tab does not show what the person said")
  const closed = await measure()
  if (fit && Math.abs(closed.width - fit.width) > 1)
    failures.push(
      `the call's tab changed width as words came (${fit.width}px, then ${closed.width}px)`,
    )
  if (closed.lines > 3)
    failures.push(`the closed tab shows ${closed.lines} lines, not three at most`)
  await tab.getByRole("button", { name: "Show transcript", exact: true }).click()
  const opened = await waitFor(
    async () => (await measure()).words > closed.words + 40,
    3_000,
  )
  const open = await measure()
  if (!opened) failures.push("Show transcript did not open the call's tab")
  if (Math.abs(open.width - closed.width) > 1)
    failures.push(
      `opening the call's tab changed its width (${closed.width}px, then ${open.width}px)`,
    )
  if (!(await words.locator(".voice-tab-who", { hasText: "You" }).first().isVisible()))
    failures.push("the open tab does not say who said each line")
  await shot("transcript")
  await tab.getByRole("button", { name: "Hide transcript", exact: true }).click()
  if (
    !(await waitFor(
      async () => Math.abs((await measure()).words - closed.words) < 1,
      3_000,
    ))
  )
    failures.push(
      "Hide transcript did not bring the call's tab back to its closed height",
    )

  // Muting the microphone throws away what it half heard.
  const clears = () =>
    realtime.received.filter((event) => event.type === "input_audio_buffer.clear").length
  const cleared = clears()
  await pane.getByRole("button", { name: "Mute microphone", exact: true }).click()
  if (!(await waitFor(() => clears() === cleared + 1, 5_000)))
    failures.push("muting the microphone did not clear what it heard")
  await expectShown(run.page, "Microphone off", failures)
  await pane.getByRole("button", { name: "Unmute microphone", exact: true }).click()
  await expectShown(run.page, "Listening", failures)

  // Away from the window, the call's switches float on the pill: the same
  // call, shown in `call.html`, which the host opens as a small window over
  // other apps. Here it is another tab, and the fake host carries the
  // picture and the presses between the two as the real one does. A
  // browser's page cannot lose the front on its own, so the fake host is
  // told the window has, as the real host hears it from the system.
  const pill = await run.page.context().newPage()
  await pill.setViewportSize({ width: 300, height: 48 })
  await pill.addInitScript(gatewayHost, { endpoint: null, credential: null })
  await pill.goto(`${new URL(run.page.url()).origin}/call.html`)
  const face = pill.locator(".call-pill")
  // The page is up before it is judged empty: a pill that has not drawn
  // yet is not a pill that stayed away.
  await pill
    .locator(".call-pill-page")
    .waitFor({ timeout: 10_000 })
    .catch(() => failures.push("the pill's page did not load"))
  await sleep(300)
  if ((await face.count()) > 0)
    failures.push("the pill shows while the window with the call is in front")
  const front = (inFront) =>
    run.page.evaluate((inFront) => window.__fakeHostDesktopInFront(inFront), inFront)
  await front(false)
  const pillSays = (words) =>
    waitFor(
      async () =>
        (await face.count()) === 1 &&
        (await face.locator(".call-pill-state").innerText()).trim() === words,
      5_000,
    )
  if (!(await pillSays("Listening")))
    failures.push("away from the window, the pill does not show the listening call")
  else {
    const named = (await face.locator(".call-pill-title").innerText()).trim()
    if (named === "") failures.push("the pill names no chat")
    if (run.evidence)
      await pill.screenshot({
        path: join(run.evidence, "voice-pill.png"),
        omitBackground: true,
      })
    // The motion chosen in Settings is the pill's too: the choice is kept
    // in storage both pages share, and the pill follows a change to it.
    const pillMotion = () =>
      pill.evaluate(() => document.documentElement.dataset.motion ?? null)
    const chooseMotion = (choice) =>
      run.page.evaluate((choice) => {
        if (choice === null) localStorage.removeItem("nessa.desktop.motion")
        else localStorage.setItem("nessa.desktop.motion", choice)
      }, choice)
    const motionBefore = await run.page.evaluate(() =>
      localStorage.getItem("nessa.desktop.motion"),
    )
    await chooseMotion("reduced")
    if (!(await waitFor(async () => (await pillMotion()) === "reduced", 5_000)))
      failures.push(
        `with Reduced motion chosen the pill's page is ${await pillMotion()}, not reduced`,
      )
    await chooseMotion("full")
    if (!(await waitFor(async () => (await pillMotion()) === "full", 5_000)))
      failures.push(
        `with Full motion chosen the pill's page is ${await pillMotion()}, not full`,
      )
    await chooseMotion(motionBefore)
    // The chat's name on the pill brings the call's chat to the front of
    // the window: with another chat focused beside it, and no review
    // waiting in it, the pane showing the call takes the focus.
    await run.page.keyboard.press(keys.newSessionBeside)
    const beside = await waitFor(
      async () =>
        (await run.page.locator(css.pane).count()) === 2 &&
        (await run.page.locator(`${css.focusedPane} .voice-glow`).count()) === 0,
      10_000,
    )
    if (!beside)
      failures.push("a new session beside did not take the focus from the call's chat")
    else {
      await face.locator(".call-pill-name").click()
      if (
        !(await waitFor(
          async () =>
            (await run.page.locator(`${css.focusedPane} .voice-glow`).count()) === 1,
          5_000,
        ))
      )
        failures.push(
          "pressing the chat's name on the pill did not focus the call's chat",
        )
      // Back to one pane: the new session is focused again and closed.
      await run.page
        .locator(css.pane)
        .filter({ has: run.page.locator(css.paneHome) })
        .locator(css.field)
        .click()
      await run.page.keyboard.press(keys.closePane)
      if (
        !(await waitFor(
          async () =>
            (await run.page.locator(css.pane).count()) === 1 &&
            (await run.page.locator(`${css.focusedPane} .voice-glow`).count()) === 1,
          10_000,
        ))
      )
        failures.push("closing the session beside did not leave the call's chat alone")
    }
    // Its microphone switch is the call's own: the composer follows it,
    // and what the microphone half heard is thrown away as before.
    const pillCleared = clears()
    await face.getByRole("button", { name: "Mute microphone", exact: true }).click()
    if (!(await waitFor(() => clears() === pillCleared + 1, 5_000)))
      failures.push("muting on the pill did not mute the call")
    if (!(await pillSays("Muted"))) failures.push("the pill does not say Muted")
    if (
      !(await pane
        .getByRole("button", { name: "Unmute microphone", exact: true })
        .isVisible())
    )
      failures.push("the composer does not show the microphone the pill muted")
    await face.getByRole("button", { name: "Unmute microphone", exact: true }).click()
    if (!(await pillSays("Listening")))
      failures.push("unmuting on the pill did not bring the call back to listening")
    await face.getByRole("button", { name: "Mute voice", exact: true }).click()
    if (
      !(await pane
        .getByRole("button", { name: "Unmute voice", exact: true })
        .waitFor({ timeout: 5_000 })
        .then(() => true)
        .catch(() => false))
    )
      failures.push("the composer does not show the voice the pill muted")
    await face.getByRole("button", { name: "Unmute voice", exact: true }).click()
    await pane
      .getByRole("button", { name: "Mute voice", exact: true })
      .waitFor({ timeout: 5_000 })
      .catch(() => failures.push("unmuting the voice on the pill did not reach the call"))
    // Pause on the pill hangs up with the provider and keeps the call: the
    // pill stays, saying so, and the composer offers Resume. Resume opens a
    // new provider call, handed what was said before the pause.
    const callsBeforePause = realtime.calls()
    await face.getByRole("button", { name: "Pause call", exact: true }).click()
    if (!(await waitFor(() => !realtime.open(), 5_000)))
      failures.push("Pause on the pill left the provider's call open")
    if (!(await pillSays("Paused")))
      failures.push("the paused call's pill does not say Paused")
    else if (run.evidence)
      await pill.screenshot({
        path: join(run.evidence, "voice-pill-paused.png"),
        omitBackground: true,
      })
    if (
      !(await pane
        .getByRole("button", { name: "Resume call", exact: true })
        .waitFor({ timeout: 5_000 })
        .then(() => true)
        .catch(() => false))
    )
      failures.push("the composer does not offer Resume for the call paused on the pill")
    const toldBeforeResume = messages().length
    await face.getByRole("button", { name: "Resume call", exact: true }).click()
    if (
      !(await waitFor(
        () => realtime.open() && realtime.calls() === callsBeforePause + 1,
        10_000,
      ))
    )
      failures.push(
        `Resume on the pill opened ${realtime.calls() - callsBeforePause} calls, not one`,
      )
    if (!(await pillSays("Listening")))
      failures.push("the resumed call's pill does not say Listening")
    const recapped = await waitFor(
      () =>
        messages()
          .slice(toldBeforeResume)
          .some(
            (told) =>
              told.startsWith("The person paused this call") &&
              told.includes(`reply r${step.index} voice s${run.knobs.seed}`),
          ),
      5_000,
    )
    if (!recapped)
      failures.push("the resumed call was not handed what was said before the pause")
  }
  // Back in the window, the composer has the switches and the pill goes.
  await front(true)
  if (!(await waitFor(async () => (await face.count()) === 0, 5_000)))
    failures.push("the pill stays while the window with the call is in front")
  // Pause and Resume in the composer do the same as on the pill; the line
  // above the composer says the call is paused.
  const callsBeforeComposerPause = realtime.calls()
  await pane.getByRole("button", { name: "Pause call", exact: true }).click()
  if (
    !(await waitFor(async () => !realtime.open() && (await phase()) === "paused", 5_000))
  )
    failures.push(`Pause in the composer left the call ${await phase()}`)
  await expectShown(run.page, "Paused", failures, 5_000)
  await shot("paused")
  await pane.getByRole("button", { name: "Resume call", exact: true }).click()
  if (
    !(await waitFor(
      async () =>
        realtime.open() &&
        realtime.calls() === callsBeforeComposerPause + 1 &&
        (await phase()) === "listening",
      10_000,
    ))
  )
    failures.push(`Resume in the composer left the call ${await phase()}`)
  // The person opens another chat while they talk. The call goes on: its
  // chat is in no pane now, so its switches float on the pill though the
  // window is still in front, and the call still hears its chat. What is
  // said goes to the agent, and the agent's reply is handed to the voice.
  await run.page.keyboard.press(keys.newSession)
  const left = await waitFor(
    async () =>
      (await run.page.locator(`${css.focusedPane} ${css.paneHome}`).count()) === 1 &&
      (await run.page.locator(".voice-dock").count()) === 0,
    10_000,
  )
  if (!left) failures.push("a new session did not take the place of the call's chat")
  else {
    await sleep(500)
    if (!realtime.open()) failures.push("opening another chat ended the call")
    if (!(await pillSays("Listening")))
      failures.push(
        "with the call's chat in no pane, the pill does not show over the front window",
      )
    const away = prompt(run, `Again ${STRESS.reply}`, step, " voice away")
    const awaySeen = await seenTurns(run, run.main.id)
    const awayTold = messages().length
    const awayOutputs = realtime.outputs().length
    realtime.say(away)
    run.sent.set(run.main.id, (run.sent.get(run.main.id) ?? 0) + 1)
    await settled(run, run.main.id, awaySeen, away, "completed", failures)
    if (
      !(await waitFor(
        () =>
          messages()
            .slice(awayTold)
            .some((told) => told === `Agent reply:\n${SAYS.echo}${away}`),
        15_000,
      ))
    )
      failures.push(
        "with its chat in no pane, the agent's reply was not handed to the voice",
      )
    if (!realtime.outputs().slice(awayOutputs).includes("sent"))
      failures.push(
        `with its chat in no pane, send_to_agent answered ${JSON.stringify(realtime.outputs().slice(awayOutputs))}`,
      )
    if (!(await pillSays("Listening")))
      failures.push("the pill is not listening again after the reply off screen")
    // Asked to stop off screen, the voice stops the agent's running turn.
    const awayWait = prompt(run, `Okay ${STRESS.wait}`, step, " voice away")
    const awayWaiting = await seenTurns(run, run.main.id)
    realtime.say(awayWait)
    run.sent.set(run.main.id, (run.sent.get(run.main.id) ?? 0) + 1)
    if (!(await pillSays("Working")))
      failures.push("the pill does not show the call working off screen")
    // Stopped once the agent is at work on it, as the person would hear it.
    await waitFor(async () => {
      const { view } = await readWithReviews(run.client, run.main.id).then(
        (view) => ({ view }),
        () => ({ view: null }),
      )
      const turn = view?.messages.find((each) => each.userText === awayWait)
      return turn !== undefined && !ended(turn)
    }, 15_000)
    await sleep(1_000)
    const awayStop = realtime.outputs().length
    realtime.ask("stop_agent")
    await settled(run, run.main.id, awayWaiting, awayWait, "cancelled", failures)
    if (
      !(await waitFor(
        () => realtime.outputs().slice(awayStop).includes("stopped"),
        10_000,
      ))
    )
      failures.push(
        `with its chat in no pane, stop_agent answered ${JSON.stringify(realtime.outputs().slice(awayStop))}`,
      )
    if (!(await waitFor(() => pillSays("Listening"), 30_000)))
      failures.push("the pill is not listening again after the stop off screen")
    if (run.evidence)
      await run.page
        .screenshot({ path: join(run.evidence, "voice-other-chat.png") })
        .catch(() => {})
    // The chat's name on the pill brings the chat back into the pane; the
    // composer has the switches again and the pill goes.
    await face.locator(".call-pill-name").click()
    if (
      !(await waitFor(
        async () =>
          (await run.page.locator(`${css.focusedPane} .voice-glow`).count()) === 1 &&
          (await face.count()) === 0,
        10_000,
      ))
    )
      failures.push(
        "pressing the chat's name on the pill did not bring the call's chat back and put the pill away",
      )
    if (!realtime.open()) failures.push("coming back to the call's chat ended the call")
    if ((await phase()) !== "listening")
      failures.push(`back in its chat the call is ${await phase()}, not listening`)
  }
  // One call for the window. Talk in another chat would end this call, so
  // it asks first and names the chat whose call ends: Cancel leaves the
  // call as it was, and Talk here ends it and starts one in that chat.
  // Then the same from the first chat brings the call back for what follows.
  const otherId = randomUUID()
  const otherText = prompt(run, STRESS.reply, step, " voice other chat")
  await run.client.conversation.create({
    conversationId: otherId,
    agent: run.stack.agent,
  })
  await run.client.conversation.submit(
    run.client.conversation.prepare(otherId, otherText),
  )
  await settled(run, otherId, new Set(), otherText, "completed", failures)
  run.checked.push(otherId)
  await openStressConversation(run.page, otherId, await titleOf(run, otherId))
  const otherTalk = run.page
    .locator(css.focusedPane)
    .getByRole("button", { name: "Talk", exact: true })
  const moveAsked = run.page.locator("[data-voice-move]")
  const moveHere = async (what) => {
    const calls = realtime.calls()
    await moveAsked.locator('[data-voice-move-action="confirm"]').click()
    if (
      !(await waitFor(
        async () =>
          realtime.calls() === calls + 1 &&
          realtime.open() &&
          (await run.page.locator(`${css.focusedPane} .voice-glow`).count()) === 1 &&
          (await phase()) === "listening",
        15_000,
      ))
    )
      failures.push(`Talk here did not move the call to ${what}`)
  }
  if (
    !(await otherTalk
      .waitFor({ timeout: 10_000 })
      .then(() => true)
      .catch(() => false))
  )
    failures.push("another chat offers no Talk while a call is open")
  else {
    const calls = realtime.calls()
    await otherTalk.click()
    if (
      !(await moveAsked
        .waitFor({ timeout: 5_000 })
        .then(() => true)
        .catch(() => false))
    )
      failures.push("Talk in another chat did not ask before ending the open call")
    else {
      await shot("move-asked")
      if (!(await moveAsked.innerText()).includes(run.main.title))
        failures.push("the question does not name the chat whose call would end")
      await moveAsked.getByRole("button", { name: "Cancel", exact: true }).click()
      await moveAsked.waitFor({ state: "detached", timeout: 5_000 }).catch(() => {})
      if (!realtime.open() || realtime.calls() !== calls)
        failures.push("Cancel did not leave the open call as it was")
      if (!(await pillSays("Listening")))
        failures.push("after Cancel the pill does not show the call still listening")
      // The call drops while its chat is in no pane: the chat's own notice
      // is not on screen, so the window says it, naming the chat, and the
      // pill goes with the call.
      realtime.drop()
      const endedSaid = run.page.locator("[data-voice-ended]")
      if (
        !(await endedSaid
          .waitFor({ timeout: 10_000 })
          .then(() => true)
          .catch(() => false))
      )
        failures.push("a call that dropped with its chat in no pane said nothing")
      else {
        if (!(await endedSaid.innerText()).includes(run.main.title))
          failures.push("the notice of the dropped call does not name its chat")
        await shot("ended-off-screen")
        await endedSaid.locator('[data-voice-ended-action="ok"]').click()
        await endedSaid.waitFor({ state: "detached", timeout: 5_000 }).catch(() => {})
      }
      if (!(await waitFor(async () => (await face.count()) === 0, 5_000)))
        failures.push("the pill stays after its call dropped")
      // With no call open, Talk starts one at once and asks nothing.
      const dropped = realtime.calls()
      await otherTalk.click()
      if (
        !(await waitFor(
          async () =>
            realtime.calls() === dropped + 1 &&
            realtime.open() &&
            (await run.page.locator(`${css.focusedPane} .voice-glow`).count()) === 1 &&
            (await phase()) === "listening",
          15_000,
        ))
      )
        failures.push("Talk after the dropped call did not start a call in this chat")
      if ((await moveAsked.count()) > 0)
        failures.push("Talk asked about a call that had already dropped")
      if ((await face.count()) > 0)
        failures.push("the pill shows though the pane shows the chat the call talks to")
    }
  }
  await openStressConversation(run.page, run.main.id, run.main.title)
  if (
    await talk
      .waitFor({ timeout: 10_000 })
      .then(() => true)
      .catch(() => false)
  ) {
    // The call is in the other chat now: its Talk asks the same.
    await talk.click()
    await moveAsked.waitFor({ timeout: 5_000 }).catch(() => {})
    await moveHere("the first chat")
  } else if ((await phase()) !== "listening")
    failures.push(`back in the first chat the call is ${await phase()}, not listening`)
  await front(false)
  if (!(await pillSays("Listening")))
    failures.push("the pill does not come back when the window leaves the front again")

  // Asked to stop, the voice stops the running turn and hears it stopped.
  const wait = prompt(run, `Okay ${STRESS.wait}`, step, " voice")
  const waiting = await seenTurns(run, run.main.id)
  realtime.say(wait)
  run.sent.set(run.main.id, (run.sent.get(run.main.id) ?? 0) + 1)
  await expectShown(run.page, SAYS.waiting, failures)
  if (!(await waitFor(async () => (await phase()) === "working", 10_000)))
    failures.push(`the call is ${await phase()} while the agent works, not working`)
  await shot("working")
  // A stop the person talked over is cancelled with its response: the
  // turn keeps working.
  realtime.ask("stop_agent", "cancelled")
  await sleep(1_000)
  if ((await phase()) !== "working" || realtime.outputs().at(-1) === "stopped")
    failures.push("a cancelled stop_agent stopped the turn")
  // A follow-up said while the agent works goes as a second message,
  // queued behind the running turn: the call works on until both end.
  const follow = prompt(run, `Also ${STRESS.reply}`, step, " voice")
  const told = messages().length
  // Outputs since a point, so an earlier "sent" never stands for this one.
  const since = (from) => realtime.outputs().slice(from)
  const beforeFollow = realtime.outputs().length
  realtime.say(follow)
  run.sent.set(run.main.id, (run.sent.get(run.main.id) ?? 0) + 1)
  if (!(await waitFor(() => since(beforeFollow).includes("sent"), 10_000)))
    failures.push(`the follow-up answered ${JSON.stringify(since(beforeFollow))}`)
  const beforeStop = realtime.outputs().length
  realtime.ask("stop_agent")
  await settled(run, run.main.id, waiting, wait, "cancelled", failures)
  if (!(await waitFor(() => since(beforeStop).includes("stopped"), 10_000)))
    failures.push(`stop_agent answered ${JSON.stringify(since(beforeStop))}`)
  // Once the agent stops work, what it said since the first message is
  // handed over once, and the call listens again.
  const handedOnce = await waitFor(
    async () =>
      messages()
        .slice(told)
        .filter((text) => text.startsWith("Agent reply:")).length === 1 &&
      (await phase()) === "listening",
    30_000,
  )
  if (!handedOnce)
    failures.push(
      `after the stop the call is ${await phase()} and was told ${JSON.stringify(messages().slice(told))}`,
    )

  // End on the pill ends the call, as End in the composer does, and with
  // no call the pill has nothing to show.
  await pill
    .locator(".call-pill")
    .getByRole("button", { name: "End call", exact: true })
    .click()
  if (!(await waitFor(() => !realtime.open(), 10_000)))
    failures.push("End call left the call open")
  if (
    !(await waitFor(async () => (await pill.locator(".call-pill").count()) === 0, 5_000))
  )
    failures.push("the pill stays after its call ended")
  await pill.close()
  await front(true)
  if (
    !(await talk.isVisible().catch(() => false)) &&
    !(await talk
      .waitFor({ timeout: 5_000 })
      .then(() => true)
      .catch(() => false))
  )
    failures.push("Talk is not offered again after End call")
  if ((await run.page.locator(".voice-dock").count()) > 0)
    failures.push("the call's line and glow stay after End call")
  if (
    !realtime.received
      .slice(priorEvents)
      .some((event) => event.type === "response.create")
  )
    failures.push("the voice was never asked to speak")

  // A new chat's home offers Talk: the first thing said starts the chat,
  // and the call goes on in the conversation that takes the home's place.
  await run.page.keyboard.press(keys.newSession)
  const newHome = run.page.locator(`${css.focusedPane} ${css.paneHome}`)
  const homeTalk = newHome.getByRole("button", { name: "Talk", exact: true })
  // Home has its own selection: the fixture model, as the `fresh` step picks it.
  await newHome
    .locator(css.field)
    .waitFor({ timeout: 15_000 })
    .catch(() => {})
  const newModel = catalog.models.find((row) => row.modelId === run.stack.profile.model)
  await selectStressModel(run.page, newHome.locator(css.modelChip), newModel.displayName)
  if (
    !(await homeTalk
      .waitFor({ timeout: 10_000 })
      .then(() => true)
      .catch(() => false))
  )
    failures.push("a new chat's home offers no Talk")
  else {
    const focusedPhase = () =>
      run.page
        .locator(`${css.focusedPane} .voice-dock`)
        .getAttribute("data-phase", { timeout: 1_000 })
        .catch(() => null)
    const callsBeforeNew = realtime.calls()
    const unsent = prompt(run, "Unsent composer text", step, " voice draft")
    await newHome.locator(css.field).fill(unsent)
    await homeTalk.click()
    if (
      !(await waitFor(
        async () =>
          realtime.open() &&
          realtime.calls() === callsBeforeNew + 1 &&
          (await focusedPhase()) === "listening",
        15_000,
      ))
    )
      failures.push(
        `Talk on a new chat's home did not open a call (phase ${await focusedPhase()})`,
      )
    else {
      await shot("new-chat-listening")
      const first = prompt(run, `Please ${STRESS.reply}`, step, " voice new chat")
      realtime.say(first)
      await expectShown(run.page, `${SAYS.echo}${first}`, failures)
      if (
        !(await waitFor(
          async () =>
            (await run.page.locator(`${css.focusedPane} ${css.paneHome}`).count()) ===
              0 &&
            (await run.page.locator(`${css.focusedPane} .voice-glow`).count()) === 1,
          10_000,
        ))
      )
        failures.push(
          "what was said on a new chat's home did not start the chat with the call in it",
        )
      const promotedDraft = run.page.locator(`${css.focusedPane} ${css.field}`)
      if (
        (await promotedDraft.inputValue({ timeout: 5_000 }).catch(() => null)) !== unsent
      )
        failures.push(
          "the first spoken send consumed the new chat's unsent composer text",
        )
      if (
        !(await waitFor(
          () => messages().includes(`Agent reply:\n${SAYS.echo}${first}`),
          15_000,
        ))
      )
        failures.push(
          "the reply in the chat started by voice was not handed to the voice",
        )
      await shot("new-chat-started")
    }
    await run.page
      .locator(css.focusedPane)
      .getByRole("button", { name: "End call", exact: true })
      .click({ timeout: 5_000 })
      .catch(() => {})
    if (!(await waitFor(() => !realtime.open(), 10_000)))
      failures.push("End call left the call in the chat started by voice open")
  }
  await openStressConversation(run.page, run.main.id, run.main.title)

  const current = auditFiles()
    .filter((name) => !priorRecords.has(name))
    .map((file) => JSON.parse(readFileSync(file, "utf8")))
  checkVoiceReceipts(current, run.main.id, failures)
  if (!failures.length)
    await run.exclusive(async () => {
      await openAccounts(run.page)
      await unlockRequestedVault(run.client, run.page)
      await row.getByRole("button", { name: "Remove", exact: true }).click({
        timeout: 15_000,
      })
      await row.getByRole("button", { name: "Connect…", exact: true }).waitFor({
        timeout: 15_000,
      })
      if ((await run.client.voice.status()).keySaved)
        failures.push("the gateway still reports the fake voice key after removal")
      await closeSettings(run.page)
    })
}
