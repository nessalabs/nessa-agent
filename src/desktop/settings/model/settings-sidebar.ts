export const settingsSidebar = {
  width: 256,
  minContent: 420,
} as const

export function settingsSidebarFits(windowWidth: number): boolean {
  return windowWidth - settingsSidebar.width >= settingsSidebar.minContent
}
