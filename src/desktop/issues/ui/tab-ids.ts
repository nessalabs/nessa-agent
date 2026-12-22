export function tabId(project: string, tab: string): string {
  return `project-tab-${project}-${tab}`
}

export function panelId(project: string): string {
  return `project-panel-${project}`
}

export function cardId(project: string, tab: string): string {
  return `${tabId(project, tab)}-card`
}

export function hostOf(url: string): string | null {
  if (!URL.canParse(url)) return null
  const at = new URL(url)
  return at.host || null
}
