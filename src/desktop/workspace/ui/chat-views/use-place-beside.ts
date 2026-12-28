import { useEffect, useRef, useState } from "react"
import { putCompanion, removeCompanion } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import type { Companion, CompanionRef } from "../../model/companion"

const said = (one: Companion | undefined) =>
  one === undefined ? "" : JSON.stringify([one.at, one.title, one.lends ?? "everything"])

export function usePlaceBeside({
  sessionId,
  companion,
  standing,
}: {
  sessionId: string
  companion: CompanionRef
  standing: Companion | undefined
}) {
  const dispatch = useWorkspaceDispatch()
  const [asked, setAsked] = useState<Companion>()
  const now = useRef({
    standing,
    asked,
    waiting: 0,
    before: new Set<string>(),
    last: Promise.resolve<unknown>(undefined),
  })
  now.current.standing = standing

  const ask = (next: Companion | undefined) => {
    now.current.asked = next
    if (next === undefined) now.current.before.clear()
    setAsked(next)
  }
  const confirm = () => {
    const { waiting, asked, standing, before } = now.current
    if (waiting > 0 || asked === undefined) return
    const stands = said(standing)
    if (stands === said(asked) || !before.has(stands)) ask(undefined)
  }
  useEffect(confirm, [standing])

  const inTurn = async <T>(write: () => Promise<T>) => {
    now.current.waiting += 1
    const written = now.current.last.then(write)
    now.current.last = written
    try {
      return await written
    } finally {
      now.current.waiting -= 1
    }
  }

  const put = async (change: Partial<Pick<Companion, "at" | "title" | "lends">>) => {
    const from = now.current.asked ?? now.current.standing
    now.current.before.add(said(from))
    const placed: Companion = {
      ...companion,
      at: from?.at,
      title: from?.title ?? "",
      lends: from?.lends ?? "everything",
      ...change,
    }
    ask(placed)
    const outcome = await inTurn(() =>
      dispatch(putCompanion({ sessionId, companion: placed })),
    )
    const isPut = outcome === "sent"
    if (!isPut && now.current.asked === placed) ask(undefined)
    confirm()
    return isPut
  }

  const remove = (at: string) => {
    if (now.current.asked?.at === at) ask(undefined)
    const gone = { ...companion, at }
    void inTurn(() => dispatch(removeCompanion({ sessionId, companion: gone }))).then(
      confirm,
    )
  }

  return { beside: asked ?? standing, put, remove, inTurn }
}
