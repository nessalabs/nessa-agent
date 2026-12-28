import type { ReactNode } from "react"
import { useIconFamilyPreference } from "../../adapters/icon-family-preference"
import type { IconFamilyId } from "../../model/icon-family"
import type { DesktopIconFamily } from "./icon-contract"
import { DesktopIconProvider } from "./icon-provider"
import { lucideIcons } from "./lucide-icons"
import { nessaIcons } from "./nessa-icons"

export const iconFamilyDrawings: Record<IconFamilyId, DesktopIconFamily> = {
  nessa: nessaIcons,
  lucide: lucideIcons,
}

export function DesktopIconFamilyProvider({ children }: { children: ReactNode }) {
  const [family] = useIconFamilyPreference()
  return (
    <DesktopIconProvider icons={iconFamilyDrawings[family]}>
      {children}
    </DesktopIconProvider>
  )
}
