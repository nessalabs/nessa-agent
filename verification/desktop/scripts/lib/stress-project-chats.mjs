export function projectChatWitness({
  projectSelector,
  openedTab,
  said,
  css,
  captured,
  arm,
}) {
  if (arm) {
    const target = { projectSelector, openedTab, said, css }
    let frame = 0
    let beforePaint
    let pulse
    const observation = {
      sample: null,
      exposure: null,
      stop: () => {
        observer.disconnect()
        beforePaint?.disconnect()
        pulse?.remove()
        if (frame) cancelAnimationFrame(frame)
        frame = 0
      },
    }
    const done = () =>
      Boolean(observation.exposure || observation.sample?.failures.length)
    const check = () => {
      if (done()) return
      if (!observation.sample) {
        const sample = projectChatWitness(target)
        if (!sample) return
        observation.sample = sample
        if (sample.failures.length) return observation.stop()
      }
      const exposure = projectChatWitness({
        ...target,
        captured: observation.sample.transcript,
      })
      if (!exposure) return
      observation.exposure = exposure
      observation.stop()
    }
    const observer = new MutationObserver(check)
    observer.observe(document.body, {
      attributes: true,
      characterData: true,
      childList: true,
      subtree: true,
    })
    if (
      typeof requestAnimationFrame === "function" &&
      typeof ResizeObserver === "function"
    ) {
      pulse = document.createElement("div")
      pulse.style.cssText =
        "position:fixed;left:0;top:0;width:1px;height:1px;visibility:hidden;pointer-events:none"
      document.documentElement.append(pulse)
      beforePaint = new ResizeObserver(check)
      beforePaint.observe(pulse)
      const tick = () => {
        frame = 0
        if (done()) return
        pulse.style.width = pulse.style.width === "1px" ? "2px" : "1px"
        frame = requestAnimationFrame(tick)
      }
      frame = requestAnimationFrame(tick)
    }
    return observation
  }
  const [project, ...otherProjects] = document.querySelectorAll(projectSelector)
  if (!project || otherProjects.length) return false
  const [selected, ...otherSelected] = project.querySelectorAll(
    `${css.projectTab}[aria-selected="true"]`,
  )
  if (!selected?.id || otherSelected.length || selected.dataset.tab !== openedTab)
    return false
  const [sheet, ...otherSheets] = project.querySelectorAll(":scope > .project-tab-body")
  if (
    !sheet?.id ||
    otherSheets.length ||
    sheet.getAttribute("role") !== "tabpanel" ||
    sheet.getAttribute("aria-labelledby") !== selected.id ||
    selected.getAttribute("aria-controls") !== sheet.id ||
    [selected, sheet].some(
      (element) => document.querySelectorAll(`#${CSS.escape(element.id)}`).length !== 1,
    )
  )
    return false
  const [pane, ...otherPanes] = sheet.querySelectorAll(
    `:scope > .project-chat ${css.focusedPane}`,
  )
  if (!pane || otherPanes.length) return false
  const [transcript, ...otherTranscripts] = pane.querySelectorAll(
    `${css.transcript}[data-transcript-view]`,
  )
  if (!transcript || otherTranscripts.length) return false
  if (captured) {
    if (transcript !== captured) return false
    const [text, ...otherText] = [
      ...transcript.querySelectorAll(
        `${css.message}[data-role="user"] .workspace-bubble > p`,
      ),
    ].filter((each) => each.textContent?.trim() === said)
    const exposed = (el) =>
      el &&
      !el.closest('[inert], [aria-hidden="true"]') &&
      el.checkVisibility({ opacityProperty: true, visibilityProperty: true })
    if (otherText.length || ![selected, transcript, text].every(exposed)) return false
    const bubble = text.parentElement
    const box = bubble.getBoundingClientRect()
    if (
      !bubble.contains(
        document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2),
      )
    )
      return false
  }

  const laidOut = (el) => Boolean(el?.getClientRects().length)
  const sheetBox = sheet.getBoundingClientRect()
  const transcriptBox = transcript.getBoundingClientRect()
  const transcriptTop = transcriptBox.top - sheetBox.top
  const menu = pane.querySelector('[aria-label^="Pane Actions"]')?.getBoundingClientRect()
  const tab = project.querySelector(css.projectTab)?.getBoundingClientRect()
  const failures = []
  if (laidOut(pane.querySelector(".workspace-pane-name")))
    failures.push("a chat tab still shows its pane name")
  if (laidOut(pane.querySelector('[aria-label^="Close Pane"]')))
    failures.push("a chat tab still shows the pane ×")
  if (!menu || sheetBox.right - menu.right > 64 || menu.top - sheetBox.top > 32)
    failures.push(
      `the pane menu is not in the sheet's top-right corner: ${JSON.stringify(menu)} in ${JSON.stringify(sheetBox)}`,
    )
  if (transcriptBox.width <= 0 || transcriptBox.height <= 0)
    failures.push(
      `the transcript's box collapsed to ${transcriptBox.width} × ${transcriptBox.height} px`,
    )
  if (transcriptTop > 24)
    failures.push(
      `the transcript starts ${Math.round(transcriptTop)} px below the sheet's top`,
    )
  if (!tab || Math.abs(tab.left - sheetBox.left) > 1)
    failures.push(`the first tab starts at ${tab?.left}, the sheet at ${sheetBox.left}`)
  return { failures, transcript }
}
