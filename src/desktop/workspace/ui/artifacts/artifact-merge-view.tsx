import { Button } from "@nessa-ui/react/button"
import { ReplyMarkdown } from "@nessa-ui/react/reply-markdown"
import {
  joinBlocks,
  mergeConflicts,
  type ArtifactMerge as Merge,
  type ArtifactBlocks,
} from "../../model/artifact-merge"

export function ArtifactMerge({
  merge,
  agent,
  onSettle,
}: {
  merge: Merge
  agent: string
  onSettle: (index: number, choice: "mine" | "theirs") => void
}) {
  const left = mergeConflicts(merge)
  return (
    <div className="artifact-merge" data-artifact-merge="">
      <div className="artifact-merge-column">
        <p className="artifact-merge-lead" role="status">
          {left === 1
            ? `You and ${agent} changed the same part. Pick which one to keep.`
            : `You and ${agent} changed the same parts. Pick which ones to keep.`}
        </p>
        {merge.chunks.map((chunk, index) =>
          chunk.kind === "same" ? (
            <Blocks key={index} blocks={chunk.blocks} quiet />
          ) : chunk.choice ? (
            <Blocks
              key={index}
              blocks={chunk.choice === "mine" ? chunk.mine : chunk.theirs}
            />
          ) : (
            <section
              key={index}
              className="artifact-merge-conflict"
              data-artifact-conflict={index}
            >
              <Side
                label="Yours"
                blocks={chunk.mine}
                action="Keep mine"
                onPick={() => onSettle(index, "mine")}
              />
              <Side
                label={agent}
                blocks={chunk.theirs}
                action="Take theirs"
                onPick={() => onSettle(index, "theirs")}
              />
            </section>
          ),
        )}
      </div>
    </div>
  )
}

function Side({
  label,
  blocks,
  action,
  onPick,
}: {
  label: string
  blocks: ArtifactBlocks
  action: string
  onPick: () => void
}) {
  return (
    <div className="artifact-merge-side">
      <div className="artifact-merge-side-head">
        <span className="artifact-merge-side-label">{label}</span>
        <Button variant="secondary" size="sm" onClick={onPick}>
          {action}
        </Button>
      </div>
      {blocks.length > 0 ? (
        <Blocks blocks={blocks} />
      ) : (
        <p className="artifact-merge-removed">Removed</p>
      )}
    </div>
  )
}

function Blocks({ blocks, quiet }: { blocks: ArtifactBlocks; quiet?: boolean }) {
  return (
    <div className="artifact-merge-blocks" data-quiet={quiet || undefined}>
      <ReplyMarkdown>{joinBlocks(blocks)}</ReplyMarkdown>
    </div>
  )
}
