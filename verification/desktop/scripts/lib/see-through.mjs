/**
 * The see-through sampler: on every frame, whether any cover lets what it
 * covers show through (`src/desktop/ui/cover.ts`, CODING_STANDARDS.md
 * "Covers"). Two ways it can:
 *
 *   faded    a cover (`[data-cover]`) drawn at less than full opacity — its
 *            own or an ancestor's, as the frame paints it, mid-animation
 *            included — other than one handing over as it leaves
 *            (`[data-leaving]`);
 *   exposed  a moving part of a covered region (`[data-under-cover]`, each
 *            `[data-flip-id]` in it) starting before every cover's left
 *            edge, give or take the gutter a column keeps empty there: a
 *            cover sliding without what it covers, which then shows beside it.
 *
 *   blank    a region still hidden (`[data-under-cover]`, its contents not
 *            painted) on a frame with no cover drawn: the cover lifted a
 *            frame before what it hid came back.
 *
 * And one more, read around a single action rather than per frame:
 *
 *   started  `entrancesStartedBy`: the keyframe animations an action started
 *            on what was already on screen. A change to the motion setting
 *            must start none (`adapters/motion-preference.ts`).
 *
 * Shared by the stress check's `seeThrough` step and `covers.mjs`, with the
 * actions both sample, below.
 */
import { css, keys, names, selectorFor } from "./selectors.mjs"

/** Starts sampling every frame. Read the result with `stopSeeThrough`. */
export async function startSeeThrough(page) {
  await page.evaluate(() => {
    const state = { frames: 0, failures: [], running: true }
    window.__seeThrough = state
    const rect = (element) => element.getBoundingClientRect()
    const drawn = (box) => box.width > 0.5 && box.height > 0.5
    const opacity = (element) => {
      let product = 1
      for (let at = element; at && at !== document.documentElement; at = at.parentElement)
        product *= Number(getComputedStyle(at).opacity)
      return product
    }
    const keep = (line) => {
      if (state.failures.length < 40 && !state.failures.includes(line))
        state.failures.push(line)
    }
    const sample = () => {
      if (!state.running) return
      state.frames += 1
      const frame = state.frames
      const covers = [...document.querySelectorAll("[data-cover]")]
        .map((element) => ({ element, box: rect(element) }))
        .filter(({ box }) => drawn(box))
      for (const { element } of covers) {
        if (element.hasAttribute("data-leaving")) continue
        const seen = opacity(element)
        if (seen < 0.999)
          keep(
            `faded: the ${element.dataset.cover} cover is drawn at opacity ${seen.toFixed(2)} (frame ${frame})`,
          )
      }
      // Every moving part of a covered region starts inside a cover. Covers
      // move by their left edge, as the sidebar folds beside them; their
      // right is the window's or the right panel's, which is drawn over what
      // reaches past it. A column's box takes in the gutter it keeps empty
      // at its edge, so a part may start one gutter before its cover.
      const gutter = Number.parseFloat(
        getComputedStyle(
          document.querySelector("[data-surface]") ?? document.body,
        ).getPropertyValue("--desktop-gutter"),
      )
      const slack = (Number.isFinite(gutter) ? gutter : 0) + 1
      // What a cover hides is not painted while it is up (`layouts.css`): a
      // region still marked once no cover is drawn shows its panes empty.
      if (covers.length === 0 && document.querySelector("[data-under-cover]"))
        keep(
          `blank: a region is still hidden with no cover drawn over it (frame ${frame})`,
        )
      if (covers.length > 0)
        for (const region of document.querySelectorAll("[data-under-cover]"))
          for (const part of region.querySelectorAll("[data-flip][data-flip-id]")) {
            const box = rect(part)
            if (!drawn(box)) continue
            const left = Math.max(0, box.left)
            const right = Math.min(innerWidth, box.right)
            if (right - left < 1) continue
            const under = covers.some(
              ({ box: cover }) => left >= cover.left - slack && left < cover.right,
            )
            if (!under) {
              const nearest = covers
                .map(({ box: cover }) => cover)
                .reduce((a, c) =>
                  Math.abs(c.left - left) < Math.abs(a.left - left) ? c : a,
                )
              keep(
                `exposed: covered ${part.dataset.flipId} starts at ${Math.round(left)}, before its cover's edge at ${Math.round(nearest.left)} (frame ${frame})`,
              )
            }
          }
      requestAnimationFrame(sample)
    }
    requestAnimationFrame(sample)
  })
}

/** Stops sampling: how many frames were read, and each see-through found. */
export async function stopSeeThrough(page) {
  return page.evaluate(async () => {
    const state = window.__seeThrough
    if (!state)
      return { frames: 0, failures: ["the see-through sampler was not started"] }
    await new Promise((settle) => requestAnimationFrame(() => settle()))
    state.running = false
    return { frames: state.frames, failures: state.failures }
  })
}

/**
 * The keyframe animations `action` started on elements that were already on
 * the page, still running two frames later: an entrance replayed on what was
 * already there. Each is named by its keyframes and its element's class.
 */
export async function entrancesStartedBy(page, action) {
  await page.evaluate(() => {
    window.__entrancesBefore = new Set(document.getAnimations())
    window.__elementsBefore = new WeakSet(document.querySelectorAll("*"))
  })
  await action()
  return page.evaluate(async () => {
    const frame = () => new Promise((settle) => requestAnimationFrame(() => settle()))
    await frame()
    await frame()
    return document
      .getAnimations()
      .filter(
        (animation) =>
          !window.__entrancesBefore.has(animation) &&
          animation.animationName !== undefined &&
          animation.playState === "running" &&
          Number.isFinite(Number(animation.effect?.getComputedTiming().endTime)) &&
          window.__elementsBefore.has(animation.effect?.target),
      )
      .map(
        (animation) =>
          `${animation.animationName} on ${animation.effect.target.className.toString().split(" ")[0] || animation.effect.target.tagName}`,
      )
  })
}

/** Long enough for any motion the window has (all under 400 ms) to land. */
const settle = (page, ms = 700) => page.waitForTimeout(ms)

/** Runs `action` under the sampler; the see-throughs it found. */
async function sampled(page, action) {
  await startSeeThrough(page)
  await action()
  const { frames, failures } = await stopSeeThrough(page)
  return frames < 5 ? [`only ${frames} frames were sampled`, ...failures] : failures
}

/** Settings › Appearance › Motion's choice named `label`, as a person picks it. */
const motionChoice = (page, label) =>
  page.locator(selectorFor.settingRow("animations")).getByText(label, { exact: true })

/**
 * Settings › Appearance › Motion from Reduced through Full, Reduced, System
 * and Full again: Settings opaque on every frame, and no choice replaying an
 * entrance on what is already shown. Leaves Settings open on that tab, at
 * Full; the caller puts the choice back.
 */
export async function motionSwitch(page) {
  const failures = []
  if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
  await page.locator(css.settingsCategory, { hasText: "Appearance" }).click()
  await page.locator(css.settingsTab, { hasText: "Motion" }).click()
  await motionChoice(page, "Reduced").click()
  await settle(page)
  for (const label of ["Full", "Reduced", "System", "Full"]) {
    failures.push(
      ...(
        await sampled(page, async () => {
          const started = await entrancesStartedBy(page, () =>
            motionChoice(page, label).click(),
          )
          for (const name of started)
            failures.push(`choosing ${label} replayed ${name} on what was already shown`)
          await settle(page)
        })
      ).map((line) => `choosing ${label}: ${line}`),
    )
  }
  return failures
}

/** ⌘, opens Settings and its back button leaves it, both sampled. */
export async function settingsOpen(page) {
  const failures = await sampled(page, async () => {
    await page.keyboard.press(keys.settings)
    await page.locator(css.settings).waitFor({ timeout: 10_000 })
    await settle(page)
    await page.getByRole("button", { name: names.leaveSettings }).first().click()
    await page.waitForSelector(css.settings, { state: "detached", timeout: 10_000 })
    await settle(page)
  })
  return failures
}

/**
 * ⌘B twice, each fold sampled from rest to rest: a covered part may stand
 * where it rests, and not further out on the way.
 */
async function foldAndUnfold(page) {
  const failures = []
  for (const way of ["fold", "unfold"])
    failures.push(
      ...(
        await sampled(page, async () => {
          await page.keyboard.press(keys.toggleSidebar)
          await settle(page)
        })
      ).map((line) => `${way}: ${line}`),
    )
  return failures
}

/**
 * With the Agents overview up, ⌘B folds and unfolds the sidebar, each sampled; Escape then leaves.
 */
export async function overviewFold(page) {
  await page.keyboard.press(keys.overview)
  await page
    .locator(".workspace-overview-layer[data-covered]")
    .waitFor({ timeout: 10_000 })
  await settle(page)
  const failures = await foldAndUnfold(page)
  failures.push(
    ...(
      await sampled(page, async () => {
        await page.keyboard.press("Escape")
        await settle(page)
      })
    ).map((line) => `leave: ${line}`),
  )
  return failures
}

/** The New channel flow, ⌘B folding and unfolding beside it, each sampled; Escape then leaves. */
export async function newChannelFold(page) {
  const head = page.locator(`${css.sidebar} .workspace-section-head`).first()
  await head.hover()
  await head.locator(css.channelAdd).click({ timeout: 10_000 })
  await page.locator(css.newChannel).waitFor({ timeout: 10_000 })
  await settle(page)
  const failures = await foldAndUnfold(page)
  failures.push(
    ...(
      await sampled(page, async () => {
        await page.keyboard.press("Escape")
        await settle(page)
      })
    ).map((line) => `leave: ${line}`),
  )
  return failures
}

/**
 * A place's page: nessa's mark flips the sidebar to Places and its page
 * covers the content, ⌘B folds and unfolds the sidebar under it, and the
 * mark flips back. On every frame, what the page covers is under it.
 */
export async function placeFold(page) {
  const failures = (
    await sampled(page, async () => {
      await page.locator(css.sidebarViewToggle).click()
      await page.locator(css.placeView).waitFor({ timeout: 10_000 })
      await settle(page)
    })
  ).map((line) => `open: ${line}`)
  failures.push(...(await foldAndUnfold(page)))
  failures.push(
    ...(
      await sampled(page, async () => {
        await page.locator(css.sidebarViewToggle).click()
        await page.locator(css.placeView).waitFor({ state: "detached", timeout: 10_000 })
        await settle(page)
      })
    ).map((line) => `leave: ${line}`),
  )
  return failures
}
