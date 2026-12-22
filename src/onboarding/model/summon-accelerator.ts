import type { ShortcutsDocument } from "@nessa/client"

export function summonAccelerator(shortcuts: ShortcutsDocument): string | undefined {
  return shortcuts.bindings.find(
    (binding) => binding.action === "panel.summon" && binding.scope === "global",
  )?.keys
}
