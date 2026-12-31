import { refusalCode, type WindowClient } from "@nessa/client/internal"
import type { KeepAnswer, KeptPagesSource } from "../../application/kept-pages"

export type KeepsPages = {
  readonly artifacts: Pick<
    WindowClient["artifacts"],
    "addKeptPage" | "removeKeptPage" | "followKeptPages"
  >
}

const answers: Readonly<Record<string, KeepAnswer>> = {
  kept_page_limit_reached: "full",
  artifact_not_found: "gone",
}

const answered = async (asked: Promise<unknown> | undefined): Promise<KeepAnswer> => {
  if (!asked) return "failed"
  try {
    await asked
    return "done"
  } catch (error) {
    const code = refusalCode(error)
    if (code !== undefined && Object.hasOwn(answers, code))
      return answers[code] ?? "failed"
    console.warn("The kept pages did not change", error)
    return "failed"
  }
}

export function gatewayKeptPages(
  client: () => KeepsPages | null,
  retry: () => Promise<void>,
): KeptPagesSource {
  return {
    add: ({ artifactId, version, title }) =>
      answered(client()?.artifacts.addKeptPage({ artifactId, version, title })),
    remove: (artifactId) => answered(client()?.artifacts.removeKeptPage({ artifactId })),
    follow: (show) => {
      const stopped = new AbortController()
      const { signal } = stopped
      const follow = async () => {
        while (!signal.aborted) {
          try {
            const kept = client()?.artifacts.followKeptPages({ signal })
            if (kept)
              for await (const { changes } of kept)
                changes.slice(-1).forEach(({ pages }) => show(pages))
          } catch (error) {
            console.warn("The kept pages are not followed; trying again", error)
          }
          if (!signal.aborted) await retry()
        }
      }
      void follow()
      return () => stopped.abort()
    },
  }
}
