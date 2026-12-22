import { useContext, useMemo } from "react"
import { folderRefusalWords } from "../adapters/installed-apps-gateway"
import { signInAfterInstall } from "../adapters/open-standalone-app"
import { noAppYet } from "../model/app-changes"
import { InstalledAppsContext } from "./installed-apps-context"

export function useAppFolder(): (() => void) | undefined {
  const { gateway, installable, chooseAppFolder, setUp, update, requestId, changes } =
    useContext(InstalledAppsContext)
  return useMemo(() => {
    if (!gateway || !installable || !chooseAppFolder) return undefined
    return () =>
      void changes.run(
        { appId: noAppYet, change: "folder" },
        async (from) => {
          const chosen = await chooseAppFolder()
          from.ensureLive()
          if (chosen === null) return
          const pkg = { ...chosen, assets: [...chosen.assets] }
          const review = await from.review(pkg)
          const installed = await from.installed()
          const placed = installed.some(({ appId }) => appId === review.appId)
            ? await update(gateway, pkg)
            : await setUp(gateway, pkg, review)
          if (placed) await signInAfterInstall(from, pkg, review, requestId)
        },
        folderRefusalWords,
      )
  }, [gateway, installable, chooseAppFolder, setUp, update, requestId, changes])
}
