import { useCallback, useContext, useEffect, useReducer, useRef } from "react"
import type { AppCatalogueEntry } from "@nessa/client"
import {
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

export interface AppCatalogue {
  readonly reading: CatalogueReading
  readonly add: ((appId: string, digest: string) => Promise<void>) | undefined
}

export function useAppCatalogue(): AppCatalogue {
  const { gateway, installable, listing, setUp, refresh } =
    useContext(InstalledAppsContext)
  const [reader, dispatch] = useReducer(
    catalogueAfter<InstalledAppsGateway>,
    unaskedCatalogue,
  )
  const asks = useRef(0)
  const shownFor = useRef<InstalledAppsGateway | undefined>(undefined)
  useEffect(() => {
    shownFor.current = gateway
    return () => {
      shownFor.current = undefined
    }
  }, [gateway])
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
    async (appId: string, digest: string) => {
      if (!gateway) return
      const checked = await gateway
        .catalogueRead(appId, digest)
        .catch((cause: unknown) => {
          refresh()
          throw cause
        })
      if (shownFor.current !== gateway) return
      await setUp(checked.package, checked.review)
    },
    [gateway, refresh, setUp],
  )
  return {
    reading: catalogueShown(reader, gateway),
    add: gateway && installable ? add : undefined,
  }
}
