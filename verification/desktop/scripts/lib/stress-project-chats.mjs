export function readProjectChatLayout({ projectSelector, openedTab, said, css }) {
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
    selected.getAttribute("aria-controls") !== sheet.id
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
  const [bubble, ...otherBubbles] = [
    ...transcript.querySelectorAll(`${css.message}[data-role="user"] .workspace-bubble`),
  ].filter((each) => each.textContent?.trim() === said)
  const laidOut = (el) => Boolean(el?.getClientRects().length)
  const visible = (el) =>
    laidOut(el) && !el.closest("[inert]") && getComputedStyle(el).visibility === "visible"
  if (otherBubbles.length || ![selected, transcript, bubble].every(visible)) return false

  const box = (el) => el?.getBoundingClientRect().toJSON() ?? null
  return {
    sheet: box(sheet),
    nameShown: laidOut(pane.querySelector(".workspace-pane-name")),
    closeShown: laidOut(pane.querySelector('[aria-label^="Close Pane"]')),
    menu: box(pane.querySelector('[aria-label^="Pane Actions"]')),
    transcript: box(transcript),
    tab: box(project.querySelector(css.projectTab)),
  }
}
