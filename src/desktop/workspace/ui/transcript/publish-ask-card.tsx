import { Button } from "@nessa-ui/react/button"
import { LinkAddress, openShareBox } from "../../../publish"
import { approve, deny } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { useRememberedValue } from "../../adapters/store/remembered-session"
import { selectAnswer } from "../../adapters/store/selectors"
import {
  answeredElsewhere,
  answering,
  outputsAt,
} from "../../application/workspace-state"
import { publishAskWords, type PublishAsk } from "../../model/publish-ask"
import { shownWhole, type Approval, type ApprovalOption } from "../../model/transcript"
import { failureCopy } from "../failure-copy"
import { ApprovalLoading, DeadlineRing } from "./approval-card"
import { publishAskTitle } from "./approval-request"
import { Saying, spoken } from "./said"
import "./publish-ask-card.css"

export function PublishAskFacts({ ask }: { ask: PublishAsk }) {
  return (
    <div className="publish-ask-facts">
      {ask.url === undefined ? null : <LinkAddress url={ask.url} />}
      {ask.note === undefined ? null : <span>What changed: {ask.note}</span>}
      <span>{publishAskWords(ask).who}</span>
    </div>
  )
}

export function PublishAskCard({
  sessionId,
  approval,
  ask,
}: {
  sessionId: string
  approval: Approval
  ask: PublishAsk
}) {
  const dispatch = useWorkspaceDispatch()
  const answerLive = useWorkspaceSelector((state) =>
    selectAnswer(state, sessionId, approval.id),
  )
  const answer = useRememberedValue(sessionId, answerLive)
  const gatewayId = useWorkspaceSelector((state) => outputsAt(state.workspace, sessionId))
  if (answeredElsewhere(answer, approval.id)) return null
  const off = answering(answer, approval.id) || !shownWhole(approval)
  const title = publishAskTitle(ask)
  const once = approval.options.find((each) => each.choice === "once")
  const refuse = approval.options.find((each) => each.choice === "deny")
  const said = { sessionId, approvalId: approval.id, initiator: "person" } as const
  const no = (option: ApprovalOption) => dispatch(deny({ ...said, optionId: option.id }))
  const change = async (option: ApprovalOption) => {
    if ((await no(option)) !== "sent") return
    openShareBox({
      artifact: {
        gatewayId,
        artifactId: ask.artifactId,
      },
      name: ask.title,
    })
  }
  return (
    <div
      className="publish-ask"
      role="group"
      aria-label={spoken(title)}
      data-review={approval.id}
      data-publish-ask={ask.artifactId}
    >
      <strong className="publish-ask-title">
        <Saying said={title} />
        {approval.deadline ? <DeadlineRing deadline={approval.deadline} /> : null}
      </strong>
      {approval.loading ? (
        <ApprovalLoading sessionId={sessionId} approval={approval} />
      ) : (
        <PublishAskFacts ask={ask} />
      )}
      {answer?.failure ? <span role="status">{failureCopy(answer.failure)}</span> : null}
      <div className="publish-ask-answers">
        {refuse ? (
          <>
            <Button
              variant="ghost"
              size="30"
              disabled={off}
              onClick={() => void change(refuse)}
            >
              Change…
            </Button>
            <Button
              variant="tinted"
              size="30"
              disabled={off}
              onClick={() => void no(refuse)}
            >
              Not now
            </Button>
          </>
        ) : null}
        {once ? (
          <Button
            variant="inverse"
            size="30"
            disabled={off}
            onClick={() =>
              void dispatch(approve({ ...said, scope: "once", optionId: once.id }))
            }
          >
            {publishAskWords(ask).act}
          </Button>
        ) : null}
      </div>
    </div>
  )
}
