import { Button } from "@nessa-ui/react/button"
import { LinkAddress, openShareBox } from "../../../publish"
import { approve, deny } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { useRememberedValue } from "../../adapters/store/remembered-session"
import { selectAnswer } from "../../adapters/store/selectors"
import { answeredElsewhere, answering } from "../../application/workspace-state"
import { parseQualifiedId } from "../../model/gateway-id"
import { publishAskWords, type PublishAsk } from "../../model/publish-ask"
import type { Approval, ApprovalOption } from "../../model/transcript"
import { failureCopy } from "../failure-copy"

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
  if (answeredElsewhere(answer, approval.id)) return null
  const waiting = answering(answer, approval.id)
  const { title, who, publish } = publishAskWords(ask)
  const once = approval.options.find((each) => each.choice === "once")
  const refuse = approval.options.find((each) => each.choice === "deny")
  const said = { sessionId, approvalId: approval.id, initiator: "person" } as const
  const no = (option: ApprovalOption) =>
    void dispatch(deny({ ...said, optionId: option.id }))
  return (
    <div
      className="publish-ask"
      role="group"
      aria-label={title}
      data-review={approval.id}
      data-publish-ask={ask.artifactId}
    >
      <strong>{title}</strong>
      {ask.url === undefined ? null : <LinkAddress url={ask.url} />}
      <span>{who}</span>
      {answer?.failure ? <span role="status">{failureCopy(answer.failure)}</span> : null}
      <div className="publish-ask-answers">
        {refuse ? (
          <>
            <Button
              variant="ghost"
              size="30"
              disabled={waiting}
              onClick={() => {
                openShareBox({
                  artifact: {
                    gatewayId: parseQualifiedId(sessionId).gatewayId,
                    artifactId: ask.artifactId,
                  },
                  name: ask.title,
                })
                no(refuse)
              }}
            >
              Change…
            </Button>
            <Button
              variant="tinted"
              size="30"
              disabled={waiting}
              onClick={() => no(refuse)}
            >
              Not now
            </Button>
          </>
        ) : null}
        {once ? (
          <Button
            variant="inverse"
            size="30"
            disabled={waiting}
            onClick={() =>
              void dispatch(approve({ ...said, scope: "once", optionId: once.id }))
            }
          >
            {publish}
          </Button>
        ) : null}
      </div>
    </div>
  )
}
