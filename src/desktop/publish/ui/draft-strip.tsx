import { useCallback, useState } from "react"
import { DraftBar, PageClash } from "./builders"
import { dropRefusal, type Sharing } from "./use-sharing"

export function DraftStrip({ sharing, name }: { sharing: Sharing; name: string }) {
  const [merging, setMerging] = useState(false)
  const settled = useCallback(() => setMerging(false), [])
  return (
    <>
      <DraftBar
        sharing={sharing}
        onMerge={() => {
          dropRefusal(sharing)
          setMerging(true)
        }}
      />
      {merging ? (
        <PageClash sharing={sharing} name={name} onClose={settled} onSettled={settled} />
      ) : null}
    </>
  )
}
