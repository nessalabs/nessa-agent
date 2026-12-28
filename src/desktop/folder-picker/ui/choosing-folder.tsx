import { Suspense } from "react"
import { SurfaceBoundary, lazySurface } from "../../lazy/lazy-surface"
import type { FolderChoice } from "./choose-folder"

const chooseFolder = lazySurface("Choose a folder", () => import("./choose-folder"))

export function ChoosingFolder({
  onBroken,
  ...choice
}: FolderChoice & { readonly onBroken?: () => void }) {
  return (
    <SurfaceBoundary place="overlay" onClose={onBroken ?? (() => choice.onDone(null))}>
      <Suspense fallback={null}>
        <chooseFolder.Surface {...choice} />
      </Suspense>
    </SurfaceBoundary>
  )
}
