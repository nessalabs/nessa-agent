import type { Page } from "playwright"
import { waitFor } from "../../src/index.ts"
import { openSettingsTab, settingsPanel } from "../../src/window-settings.ts"

type SampleState = {
  frames: number
  failures: string[]
  running: boolean
}

type SamplerWindow = Window & {
  __evalSeeThrough?: SampleState
  __evalEntrancesBefore?: Set<Animation>
  __evalElementsBefore?: WeakSet<Element>
}

export async function startSeeThrough(page: Page): Promise<void> {
  await page.evaluate(() => {
    const win = window as SamplerWindow
    const state: SampleState = { frames: 0, failures: [], running: true }
    win.__evalSeeThrough = state
    const rect = (element: Element) => element.getBoundingClientRect()
    const drawn = (box: DOMRect) => box.width > 0.5 && box.height > 0.5
    const opacity = (element: Element) => {
      let product = 1
      for (
        let at: Element | null = element;
        at && at !== document.documentElement;
        at = at.parentElement
      ) {
        product *= Number(getComputedStyle(at).opacity)
      }
      return product
    }
    const keep = (line: string) => {
      if (state.failures.length < 40 && !state.failures.includes(line))
        state.failures.push(line)
    }
    const sample = () => {
      if (!state.running) return
      state.frames += 1
      const frame = state.frames
      const covers = Array.from(document.querySelectorAll("[data-cover]"))
        .map((element) => ({ element, box: rect(element) }))
        .filter(({ box }) => drawn(box))
      for (const { element } of covers) {
        if (element.hasAttribute("data-leaving")) continue
        const seen = opacity(element)
        if (seen < 0.999)
          keep(
            `faded: the ${(element as HTMLElement).dataset.cover} cover is drawn at opacity ${seen.toFixed(2)} (frame ${frame})`,
          )
      }
      const gutter = Number.parseFloat(
        getComputedStyle(
          document.querySelector("[data-surface]") ?? document.body,
        ).getPropertyValue("--desktop-gutter"),
      )
      const slack = (Number.isFinite(gutter) ? gutter : 0) + 1
      if (covers.length === 0 && document.querySelector("[data-under-cover]"))
        keep(
          `blank: a region is still hidden with no cover drawn over it (frame ${frame})`,
        )
      if (covers.length > 0) {
        for (const region of Array.from(
          document.querySelectorAll("[data-under-cover]"),
        )) {
          for (const part of Array.from(
            region.querySelectorAll("[data-flip][data-flip-id]"),
          )) {
            const box = rect(part)
            if (!drawn(box)) continue
            const left = Math.max(0, box.left)
            const right = Math.min(window.innerWidth, box.right)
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
                `exposed: covered ${(part as HTMLElement).dataset.flipId} starts at ${Math.round(left)}, before its cover's edge at ${Math.round(nearest.left)} (frame ${frame})`,
              )
            }
          }
        }
      }
      requestAnimationFrame(sample)
    }
    requestAnimationFrame(sample)
  })
}

export async function stopSeeThrough(
  page: Page,
): Promise<{ readonly frames: number; readonly failures: readonly string[] }> {
  return page.evaluate(async () => {
    const win = window as SamplerWindow
    const state = win.__evalSeeThrough
    if (!state)
      return { frames: 0, failures: ["the see-through sampler was not started"] }
    await new Promise<void>((settle) => requestAnimationFrame(() => settle()))
    state.running = false
    return { frames: state.frames, failures: state.failures }
  })
}

async function waitAnimationsSettled(
  page: Page,
  abort: AbortSignal,
  what: string,
  minFrames = 0,
): Promise<void> {
  await waitFor(
    () =>
      page.evaluate(() => {
        const win = window as SamplerWindow
        const running = document
          .getAnimations()
          .filter(
            (animation) =>
              animation.playState === "running" &&
              Number.isFinite(Number(animation.effect?.getComputedTiming().endTime)),
          ).length
        return { running, frames: win.__evalSeeThrough?.frames ?? 0 }
      }),
    (state) => state.running === 0 && state.frames >= minFrames,
    abort,
    what,
  )
}

export async function entrancesStartedBy(
  page: Page,
  action: () => Promise<void>,
): Promise<readonly string[]> {
  await page.evaluate(() => {
    const win = window as SamplerWindow
    win.__evalEntrancesBefore = new Set(document.getAnimations())
    win.__evalElementsBefore = new WeakSet(Array.from(document.querySelectorAll("*")))
  })
  await action()
  return page.evaluate(async () => {
    const win = window as SamplerWindow
    const frame = () =>
      new Promise<void>((settle) => requestAnimationFrame(() => settle()))
    await frame()
    await frame()
    return document
      .getAnimations()
      .filter((animation) => {
        const cssAnimation = animation as CSSAnimation
        const target = animation.effect
          ? (animation.effect as KeyframeEffect).target
          : null
        return (
          !win.__evalEntrancesBefore?.has(animation) &&
          cssAnimation.animationName !== undefined &&
          animation.playState === "running" &&
          Number.isFinite(Number(animation.effect?.getComputedTiming().endTime)) &&
          target !== null &&
          Boolean(win.__evalElementsBefore?.has(target))
        )
      })
      .map((animation) => {
        const cssAnimation = animation as CSSAnimation
        const target = (animation.effect as KeyframeEffect).target as Element
        return `${cssAnimation.animationName} on ${target.className.toString().split(" ")[0] || target.tagName}`
      })
  })
}

export async function sampled(
  page: Page,
  action: () => Promise<void>,
): Promise<readonly string[]> {
  await startSeeThrough(page)
  await action()
  const { frames, failures } = await stopSeeThrough(page)
  return frames < 5 ? [`only ${frames} frames were sampled`, ...failures] : failures
}

const motionChoice = (page: Page, label: string) =>
  page
    .locator(`${settingsPanel} [data-setting="animations"]`)
    .getByText(label, { exact: true })

export async function motionSwitch(
  page: Page,
  abort: AbortSignal,
): Promise<readonly string[]> {
  const failures: string[] = []
  await openSettingsTab(page, abort, "Appearance", "Motion")
  await motionChoice(page, "Reduced").click()
  await waitFor(
    () =>
      page.evaluate(() => ({
        motion: localStorage.getItem("nessa.desktop.motion") ?? "system",
        running: document
          .getAnimations()
          .filter(
            (animation) =>
              animation.playState === "running" &&
              Number.isFinite(Number(animation.effect?.getComputedTiming().endTime)),
          ).length,
      })),
    (state) => state.motion === "reduced" && state.running === 0,
    abort,
    "Reduced motion choice to settle",
  )
  for (const label of ["Full", "Reduced", "System", "Full"]) {
    const expected = label.toLowerCase()
    const found = await sampled(page, async () => {
      const started = await entrancesStartedBy(page, () =>
        motionChoice(page, label).click(),
      )
      for (const name of started)
        failures.push(`choosing ${label} replayed ${name} on what was already shown`)
      await waitFor(
        () =>
          page.evaluate(() => {
            const win = window as SamplerWindow
            const running = document
              .getAnimations()
              .filter(
                (animation) =>
                  animation.playState === "running" &&
                  Number.isFinite(Number(animation.effect?.getComputedTiming().endTime)),
              ).length
            return {
              motion: localStorage.getItem("nessa.desktop.motion") ?? "system",
              running,
              frames: win.__evalSeeThrough?.frames ?? 0,
            }
          }),
        (state) => state.motion === expected && state.running === 0 && state.frames >= 6,
        abort,
        `motion choice ${label} to settle`,
      )
    })
    failures.push(...found.map((line) => `choosing ${label}: ${line}`))
  }
  return failures
}

async function foldAndUnfold(
  page: Page,
  abort: AbortSignal,
  context: string,
): Promise<readonly string[]> {
  const failures: string[] = []
  for (const way of ["fold", "unfold"]) {
    const before = await page.evaluate(
      () => document.querySelector(".workspace")?.getAttribute("data-sidebar") ?? null,
    )
    const expected = before === "open" ? "closed" : "open"
    const found = await sampled(page, async () => {
      await page.keyboard.press("ControlOrMeta+KeyB")
      await waitFor(
        () =>
          page.evaluate(() => {
            const win = window as SamplerWindow
            const workspace = document.querySelector(".workspace")
            const running = document
              .getAnimations()
              .filter(
                (animation) =>
                  animation.playState === "running" &&
                  Number.isFinite(Number(animation.effect?.getComputedTiming().endTime)),
              ).length
            return {
              sidebar: workspace?.getAttribute("data-sidebar") ?? null,
              folding: workspace?.hasAttribute("data-folding") ?? false,
              running,
              frames: win.__evalSeeThrough?.frames ?? 0,
            }
          }),
        (state) =>
          state.sidebar === expected &&
          !state.folding &&
          state.running === 0 &&
          state.frames >= 6,
        abort,
        `sidebar ${way} under ${context} to settle`,
      )
    })
    failures.push(...found.map((line) => `${way}: ${line}`))
  }
  return failures
}

export async function settingsOpen(
  page: Page,
  abort: AbortSignal,
): Promise<readonly string[]> {
  return sampled(page, async () => {
    await page.keyboard.press("ControlOrMeta+Comma")
    await waitFor(
      () => page.locator(settingsPanel).count(),
      (count) => count > 0,
      abort,
      "Settings cover to open",
    )
    await waitAnimationsSettled(page, abort, "Settings open animations to settle")
    await page.getByRole("button", { name: "Back to nessa Studio" }).first().click()
    await waitFor(
      () =>
        page.evaluate((panel) => {
          const win = window as SamplerWindow
          const running = document
            .getAnimations()
            .filter(
              (animation) =>
                animation.playState === "running" &&
                Number.isFinite(Number(animation.effect?.getComputedTiming().endTime)),
            ).length
          return {
            open: document.querySelectorAll(panel).length,
            running,
            frames: win.__evalSeeThrough?.frames ?? 0,
          }
        }, settingsPanel),
      (state) => state.open === 0 && state.running === 0 && state.frames >= 6,
      abort,
      "Settings cover to close",
    )
  })
}

export async function overviewFold(
  page: Page,
  abort: AbortSignal,
): Promise<readonly string[]> {
  await page.keyboard.press("ControlOrMeta+Shift+KeyA")
  const covered = page.locator(".workspace-overview-layer[data-covered]")
  await waitFor(
    () => covered.count(),
    (count) => count > 0,
    abort,
    "Agents overview cover to open",
  )
  await waitAnimationsSettled(page, abort, "Agents overview open animations to settle")
  const failures: string[] = [...(await foldAndUnfold(page, abort, "Agents overview"))]
  const left = await sampled(page, async () => {
    await page.keyboard.press("Escape")
    await waitFor(
      () =>
        page.evaluate(() => {
          const win = window as SamplerWindow
          const running = document
            .getAnimations()
            .filter(
              (animation) =>
                animation.playState === "running" &&
                Number.isFinite(Number(animation.effect?.getComputedTiming().endTime)),
            ).length
          return {
            open: document.querySelectorAll(".workspace-overview-layer[data-open]")
              .length,
            running,
            frames: win.__evalSeeThrough?.frames ?? 0,
          }
        }),
      (state) => state.open === 0 && state.running === 0 && state.frames >= 6,
      abort,
      "Escape to leave Agents overview",
    )
  })
  failures.push(...left.map((line) => `leave: ${line}`))
  return failures
}

export async function newProjectOpen(
  page: Page,
  abort: AbortSignal,
): Promise<readonly string[]> {
  const head = page.locator("#workspace-sidebar .workspace-section-head").first()
  await head.hover()
  const opened = await sampled(page, async () => {
    await head.locator(".workspace-section-add").click()
    await waitFor(
      () => page.locator(".new-project").count(),
      (count) => count > 0,
      abort,
      "New project dialog to open",
    )
    await waitAnimationsSettled(page, abort, "New project open animations to settle")
  })
  const failures: string[] = opened.map((line) => `open: ${line}`)
  const left = await sampled(page, async () => {
    await page.keyboard.press("Escape")
    await waitFor(
      () =>
        page.evaluate(() => {
          const win = window as SamplerWindow
          const running = document
            .getAnimations()
            .filter(
              (animation) =>
                animation.playState === "running" &&
                Number.isFinite(Number(animation.effect?.getComputedTiming().endTime)),
            ).length
          return {
            open: document.querySelectorAll(".new-project").length,
            running,
            frames: win.__evalSeeThrough?.frames ?? 0,
          }
        }),
      (state) => state.open === 0 && state.running === 0 && state.frames >= 6,
      abort,
      "Escape to leave New project",
    )
  })
  failures.push(...left.map((line) => `leave: ${line}`))
  return failures
}

export async function placeFold(
  page: Page,
  abort: AbortSignal,
): Promise<readonly string[]> {
  const opened = await sampled(page, async () => {
    await page.locator(".sidebar-view-toggle").click()
    await waitFor(
      () => page.locator('[data-cover="place-view"]').count(),
      (count) => count > 0,
      abort,
      "Places view cover to open",
    )
    await waitAnimationsSettled(page, abort, "Places view open animations to settle")
  })
  const failures: string[] = [
    ...opened.map((line) => `open: ${line}`),
    ...(await foldAndUnfold(page, abort, "Places view")),
  ]
  const left = await sampled(page, async () => {
    await page.locator(".sidebar-view-toggle").click()
    await waitFor(
      () =>
        page.evaluate(() => {
          const win = window as SamplerWindow
          const running = document
            .getAnimations()
            .filter(
              (animation) =>
                animation.playState === "running" &&
                Number.isFinite(Number(animation.effect?.getComputedTiming().endTime)),
            ).length
          return {
            open: document.querySelectorAll('[data-cover="place-view"]').length,
            running,
            frames: win.__evalSeeThrough?.frames ?? 0,
          }
        }),
      (state) => state.open === 0 && state.running === 0 && state.frames >= 6,
      abort,
      "Places view cover to close",
    )
  })
  failures.push(...left.map((line) => `leave: ${line}`))
  return failures
}
