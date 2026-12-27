import { sameWidget, type WidgetRef } from "../../widgets/model/widget-ref"

export const browserTabPlugin = "desktop-browser"

export interface ChatPanel {
  readonly tabs: readonly WidgetRef[]
  readonly front: WidgetRef
}

export function openInPanel(
  panel: ChatPanel | undefined,
  widget: WidgetRef,
  onePerPlugin = false,
): ChatPanel {
  if (!panel) return { tabs: [widget], front: widget }
  const tab = panel.tabs.find((each) => sameWidget(each, widget))
  if (tab) return tab === panel.front ? panel : { ...panel, front: tab }
  const sibling = onePerPlugin
    ? panel.tabs.findIndex((each) => each.plugin === widget.plugin)
    : -1
  if (sibling >= 0)
    return {
      tabs: panel.tabs.map((each, index) => (index === sibling ? widget : each)),
      front: widget,
    }
  return { tabs: [...panel.tabs, widget], front: widget }
}

export function showInPanel(panel: ChatPanel, widget: WidgetRef): ChatPanel {
  const tab = panel.tabs.find((each) => sameWidget(each, widget))
  return !tab || tab === panel.front ? panel : { ...panel, front: tab }
}

export function closeInPanel(panel: ChatPanel, widget: WidgetRef): ChatPanel | null {
  const at = panel.tabs.findIndex((each) => sameWidget(each, widget))
  if (at < 0) return panel
  const tabs = panel.tabs.filter((_, index) => index !== at)
  if (tabs.length === 0) return null
  if (!sameWidget(panel.front, widget)) return { ...panel, tabs }
  return { tabs, front: tabs[at] ?? tabs[at - 1] }
}
