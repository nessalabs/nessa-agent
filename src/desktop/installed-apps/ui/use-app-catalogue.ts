import { useCallback, useContext, useEffect, useReducer, useRef } from "react"
import type {
  PluginCatalogueEntry,
  PluginPackage,
  PluginReview,
} from "@nessa/client/internal"
import {
  GatewayReplacedError,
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
import { signInAfterInstall } from "../adapters/open-standalone-app"
import { appName } from "../model/app-name"
import { InstalledAppsContext } from "./installed-apps-context"

function offerOf(entry: PluginCatalogueEntry): AppOffer {
  return {
    appId: entry.pluginId,
    name: entry.name === entry.pluginId ? appName(entry.pluginId) : entry.name,
    version: entry.packageVersion,
    digest: entry.digest,
    trust: entry.trust,
    ...(entry.description === undefined ? {} : { description: entry.description }),
    inNessa: entry.requestedCapabilities,
    onComputer: entry.desktop,
    ...(entry.replaces === undefined ? {} : { replaces: entry.replaces }),
  }
}

type OfferNamed = Pick<AppOffer, "appId" | "digest" | "name">

export interface AppCatalogue {
  readonly reading: CatalogueReading
  readonly add: ((offer: OfferNamed) => Promise<void>) | undefined
  readonly update: ((offer: OfferNamed) => Promise<void>) | undefined
}

export function useAppCatalogue(): AppCatalogue {
  const { gateway, installable, listing, setUp, update, refresh, requestId, changes } =
    useContext(InstalledAppsContext)
  const [reader, dispatch] = useReducer(
    catalogueAfter<InstalledAppsGateway>,
    unaskedCatalogue,
  )
  const asks = useRef(0)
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
  const take = useCallback(
    (
      { appId, digest, name }: OfferNamed,
      change: "add" | "update",
      place: (
        from: InstalledAppsGateway,
        pkg: PluginPackage,
        review: PluginReview,
      ) => Promise<boolean>,
    ) =>
      changes.run(
        { appId, digest, change },
        async (from) => {
          const { package: pkg, review } = await from
            .catalogueRead(appId, digest)
            .catch((cause: unknown) => {
              if (!(cause instanceof GatewayReplacedError)) refresh()
              throw cause
            })
          if (!gateway || !(await place(gateway, pkg, review))) return
          await signInAfterInstall(from, pkg, review, requestId)
        },
        (cause) =>
          addRefusalWords(cause, name, change === "update" ? "updated" : "added"),
      ),
    [changes, gateway, refresh, requestId],
  )
  const add = useCallback((offer: OfferNamed) => take(offer, "add", setUp), [take, setUp])
  const updateTo = useCallback(
    (offer: OfferNamed) => take(offer, "update", update),
    [take, update],
  )
  return {
    reading: catalogueShown(reader, gateway),
    add: gateway && installable ? add : undefined,
    update: gateway && installable ? updateTo : undefined,
  }
}
