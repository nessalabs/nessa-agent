import {
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useReducer,
  useRef,
  useState,
} from "react"
import type { AppCatalogueEntry } from "@nessa/client"
import {
  AppNotPlacedError,
  addRefusalWords,
  catalogueUnreadWords,
  type InstalledAppsGateway,
} from "../adapters/installed-apps-gateway"
import {
  catalogueAfter,
  catalogueShown,
  unaskedCatalogue,
  type AddAttempt,
  type AppOffer,
  type CatalogueReading,
} from "../model/app-catalogue"
import { appMayRun, appSignsIn, handAppCredential } from "../adapters/open-standalone-app"
import { appName } from "../model/app-name"
import { InstalledAppsContext } from "./installed-apps-context"

function offerOf(entry: AppCatalogueEntry): AppOffer {
  return {
    appId: entry.appId,
    name: entry.name === entry.appId ? appName(entry.appId) : entry.name,
    version: entry.packageVersion,
    digest: entry.digest,
    trust: entry.trust,
    ...(entry.description === undefined ? {} : { description: entry.description }),
    inNessa: entry.requestedCapabilities,
    onComputer: entry.desktop,
  }
}

type OfferNamed = Pick<AppOffer, "appId" | "digest" | "name">

export interface AppCatalogue {
  readonly reading: CatalogueReading
  readonly attempt: AddAttempt | undefined
  readonly dismiss: () => void
  readonly add: ((offer: OfferNamed) => Promise<void>) | undefined
}

export function useAppCatalogue(): AppCatalogue {
  const { gateway, installable, listing, setUp, refresh, requestId } =
    useContext(InstalledAppsContext)
  const [reader, dispatch] = useReducer(
    catalogueAfter<InstalledAppsGateway>,
    unaskedCatalogue,
  )
  const asks = useRef(0)
  const attempts = useRef(0)
  const [attempt, setAttempt] = useState<AddAttempt>()
  useLayoutEffect(
    () => () => {
      attempts.current += 1
      setAttempt(undefined)
    },
    [gateway],
  )
  useEffect(() => {
    if (!gateway || listing.kind === "reading") return
    asks.current += 1
    const ask = asks.current
    dispatch({ type: "asked", source: gateway, ask })
    gateway.catalogue().then(
      (entries) =>
        dispatch({
          type: "answered",
          ask,
          reading: { kind: "read", items: entries.map(offerOf) },
        }),
      (cause: unknown) =>
        dispatch({
          type: "answered",
          ask,
          reading: { kind: "unread", text: catalogueUnreadWords(cause) },
        }),
    )
  }, [gateway, listing])
  const add = useCallback(
    async ({ appId, digest, name }: OfferNamed) => {
      if (!gateway) return
      attempts.current += 1
      const mine = attempts.current
      const live = () => attempts.current === mine
      setAttempt({ kind: "adding", appId, digest })
      try {
        const checked = await gateway
          .catalogueRead(appId, digest)
          .catch((cause: unknown) => {
            if (live()) refresh()
            throw cause
          })
        const { package: pkg, review } = checked
        const added = live() && (await setUp(gateway, pkg, review))
        if (added && appSignsIn(review) && (await appMayRun(appId)))
          await handAppCredential(gateway, appId, pkg, review.digest, requestId)
        if (live()) setAttempt(undefined)
      } catch (cause) {
        if (live())
          setAttempt({
            kind: cause instanceof AppNotPlacedError ? "notPlaced" : "refused",
            appId,
            digest,
            words: addRefusalWords(cause, name),
          })
      }
    },
    [gateway, refresh, requestId, setUp],
  )
  const dismiss = useCallback(
    () => setAttempt((last) => (last?.kind === "adding" ? last : undefined)),
    [],
  )
  return {
    reading: catalogueShown(reader, gateway),
    attempt,
    dismiss,
    add: gateway && installable ? add : undefined,
  }
}
