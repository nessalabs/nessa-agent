import {
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useReducer,
  useRef,
  useState,
} from "react"
import type { AppCatalogueEntry, CheckedAppPackage } from "@nessa/client"
import {
  AppNotPlacedError,
  addRefusalWords,
  goneFrom,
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
    ...(entry.replaces === undefined ? {} : { replaces: entry.replaces }),
  }
}

type OfferNamed = Pick<AppOffer, "appId" | "digest" | "name">

export interface AppCatalogue {
  readonly reading: CatalogueReading
  readonly attempt: AddAttempt | undefined
  readonly dismiss: () => void
  readonly add: ((offer: OfferNamed) => Promise<void>) | undefined
  readonly update: ((offer: OfferNamed) => Promise<void>) | undefined
}

export function useAppCatalogue(): AppCatalogue {
  const { gateway, installable, listing, setUp, update, refresh } =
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
  const attemptWith = useCallback(
    async (
      { appId, digest, name }: OfferNamed,
      updates: { readonly updates?: true },
      take: (from: InstalledAppsGateway, checked: CheckedAppPackage) => Promise<unknown>,
    ) => {
      if (!gateway) return
      attempts.current += 1
      const mine = attempts.current
      const live = () => attempts.current === mine
      setAttempt({ kind: "adding", appId, digest, ...updates })
      try {
        const checked = await gateway
          .catalogueRead(appId, digest)
          .catch((cause: unknown) => {
            if (live()) refresh()
            throw cause
          })
        if (live()) await take(gateway, checked)
        if (live()) setAttempt(undefined)
      } catch (cause) {
        if (live())
          setAttempt({
            kind:
              cause instanceof AppNotPlacedError
                ? "notPlaced"
                : updates.updates && goneFrom(cause)
                  ? "gone"
                  : "refused",
            appId,
            digest,
            ...updates,
            words: addRefusalWords(cause, name, updates.updates ? "updated" : "added"),
          })
      }
    },
    [gateway, refresh],
  )
  const add = useCallback(
    (offer: OfferNamed) =>
      attemptWith(offer, {}, (from, checked) =>
        setUp(from, checked.package, checked.review),
      ),
    [attemptWith, setUp],
  )
  const updateTo = useCallback(
    (offer: OfferNamed) =>
      attemptWith(offer, { updates: true }, (from, checked) =>
        update(from, checked.package),
      ),
    [attemptWith, update],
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
    update: gateway && installable ? updateTo : undefined,
  }
}
