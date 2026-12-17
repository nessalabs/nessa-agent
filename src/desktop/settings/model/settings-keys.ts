/**
 * ⌘, (or Ctrl+, on any system) opens Settings, and closes it again onto
 * where it was opened from.
 */
export function isSettingsKey(event: KeyboardEvent): boolean {
  return (event.metaKey || event.ctrlKey) && !event.altKey && event.key === ","
}
