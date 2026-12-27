import type { ShortcutPlatform } from "../model/shortcut-display"
import {
  acceleratorKeys,
  formatAccelerator,
  heldAcceleratorKeys,
  NOTHING_HELD,
  type HeldKeys,
} from "../model/shortcut-display"

export function Keycaps({
  keys,
  platform,
  pressed,
  held = NOTHING_HELD,
}: {
  keys: string
  platform: ShortcutPlatform
  held?: HeldKeys
  pressed?: "shown" | "hidden"
}) {
  const caps = acceleratorKeys(keys, platform)
  const down = heldAcceleratorKeys(keys, platform, held)
  if (caps.length === 0) return null
  return (
    <span
      role="img"
      aria-label={formatAccelerator(keys, platform)}
      className="nessa-setup-arrive flex items-center gap-2"
    >
      {caps.map((cap, index) => (
        <kbd
          key={`${cap}-${index}`}
          aria-hidden="true"
          data-pressed={pressed}
          data-held={down[index] || undefined}
          className="nessa-keycap flex h-14 min-w-14 items-center justify-center px-4 font-sans nessa-text-5 font-semibold"
        >
          {cap}
        </kbd>
      ))}
    </span>
  )
}
