import { useCallback, useState } from "react"
import type { PublishedPage } from "../model/page"
import { DraftBar, PageClash } from "./builders"

export function DraftStrip({ page }: { page: PublishedPage }) {
  const [merging, setMerging] = useState(false)
  const settled = useCallback(() => setMerging(false), [])
  return (
    <>
      <DraftBar page={page} onMerge={() => setMerging(true)} />
      {merging ? <PageClash page={page} onClose={settled} onSettled={settled} /> : null}
    </>
  )
}
