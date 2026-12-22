import { useCallback, useContext, useEffect, useReducer, useRef } from "react"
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
  type AppOffer,
  type CatalogueReading,
} from "../model/app-catalogue"
import { GatewayReplacedError } from "../adapters/while-live"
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
  readonly add: ((offer: OfferNamed) => Promise<void>) | undefined
}

export function useAppCatalogue(): AppCatalogue {
  const { gateway, installable, listing, setUp, refresh, requestId, changes } =
    useContext(InstalledAppsContext)
  const [reader, dispatch] = useReducer(
    catalogueAfter<InstalledAppsGateway>,
    unaskedCatalogue,
  )
  const asks = useRef(0)
  const here = useRef(false)
  useEffect(() => {
    here.current = true
    return () => {
      here.current = false
    }
  }, [])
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
    ({ appId, digest, name }: OfferNamed) =>
      changes.run(
        { appId, digest, change: "add" },
        async (from) => {
          const { package: pkg, review } = await from
            .catalogueRead(appId, digest)
            .catch((cause: unknown) => {
              if (!(cause instanceof GatewayReplacedError)) refresh()
              throw cause
            })
          if (!gateway || !here.current) return
          if (!(await setUp(gateway, pkg, review))) return
          if (!appSignsIn(review) || !(await appMayRun(appId))) return
          await handAppCredential(from, appId, pkg, review.digest, requestId).catch(
            (cause: unknown) => {
              if (cause instanceof GatewayReplacedError) throw cause
              throw new AppNotPlacedError(appId, cause)
            },
          )
        },
        (cause) => addRefusalWords(cause, name),
      ),
    [changes, gateway, refresh, requestId, setUp],
  )
  return {
    reading: catalogueShown(reader, gateway),
    add: gateway && installable ? add : undefined,
  }
}
