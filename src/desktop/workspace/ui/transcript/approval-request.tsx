import {
  publishAskWords,
  type PublishAsk,
  named,
  naming,
  shownCommand,
  shownName,
  type Said,
} from "../../../../conversation"
import { linkText } from "../../../publish"
import { useLayoutEffect, useRef } from "react"
import { DesktopIcon } from "../../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../../ui/menu"
import type { TooltipAttributes } from "../../../ui/tooltip"
import type {
  Approval,
  ApprovalAsk,
  ApprovalChoice,
  ApprovalOption,
  ApprovalOrigin,
} from "../../model/transcript"
import "./approval-card.css"

export function approvalAsker(origin: ApprovalOrigin, agent: string): Said {
  switch (origin.kind) {
    case "agent":
      return [agent]
    case "app":
      return ["The ", named(origin.server), " app"]
  }
}

export function approvalHead(
  approval: Pick<Approval, "origin" | "ask">,
  agent: string,
): Said {
  const { origin } = approval
  const asker = approvalAsker(origin, agent)
  if (origin.kind === "agent") return [...asker, " wants to run"]
  return approval.ask === "message"
    ? [...asker, " wants to send a message as you"]
    : [...asker, " wants to run ", named(origin.tool)]
}

export function approvalRequest(
  approval: Pick<Approval, "origin" | "ask" | "command" | "publish">,
  agent: string,
): Said {
  const asker = approvalAsker(approval.origin, agent)
  if (approval.publish) return [...asker, " asks: ", ...publishAskLine(approval.publish)]
  if (approval.ask === "message") return approvalHead(approval, agent)
  return approval.origin.kind === "app"
    ? [...asker, " wants to run ", named(approval.command)]
    : [...asker, ` wants to run ${shownCommand(approval.command)}`]
}

export const answerTips: Readonly<
  Record<ApprovalAsk, { readonly deny: string; readonly once: string }>
> = {
  tool: { deny: "Don’t run it", once: "Run it once" },
  message: { deny: "Don’t send it", once: "Send it once" },
}

const askedFor: Readonly<Record<PublishAsk["access"], string>> = {
  public: "everyone",
  link: "anyone with the link",
  private: "people you add",
}

export function publishAskLine(ask: PublishAsk): Said {
  const { act } = publishAskWords(ask)
  const who = askedFor[ask.access]
  const at = ask.url === undefined ? [] : [" at ", named(linkText(ask.url))]
  return [`${act} for ${who}: `, named(ask.title), ...at]
}

export function publishAskTitle(ask: PublishAsk): Said {
  return [`${publishAskWords(ask).act} `, named(ask.title), "?"]
}

export function approvalReason(
  approval: Pick<Approval, "origin" | "reason" | "publish" | "why">,
): Said {
  if (approval.publish) return publishAskTitle(approval.publish)
  return approval.origin.kind === "app"
    ? naming(approval.reason, [approval.origin.tool, approval.origin.server])
    : [approval.why === undefined ? approval.reason : named(approval.why)]
}

export const answerNames: Readonly<Record<ApprovalChoice, string>> = {
  deny: "Deny",
  always: "Always allow",
  once: "Allow once",
}

export function answerNamesOf({
  publish,
}: Pick<Approval, "publish">): Readonly<Record<ApprovalChoice, string>> {
  return publish
    ? { ...answerNames, deny: "Not now", once: publishAskWords(publish).act }
    : answerNames
}

export function answerTipsOf({ publish, ask }: Pick<Approval, "publish" | "ask">) {
  return publish ? { deny: "Don’t publish it", once: "Publish it" } : answerTips[ask]
}

function shortOf(label: string): string {
  const space = label.indexOf(" ")
  return space === -1 ? label : label.slice(0, space)
}

const stepEndingOperators: ReadonlySet<string> = new Set([
  "|",
  "||",
  "&&",
  ";",
  "&",
  "\\",
])

function commandWords(text: string, key: string) {
  const parts = text.split(/( +)/)
  const words: string[] = []
  for (let index = 0; index < parts.length; index++) {
    const part = parts[index]
    const next = parts[index + 2]
    if (
      part.trim() !== "" &&
      parts[index + 1] === " " &&
      next !== undefined &&
      stepEndingOperators.has(next.replace(/\n+$/, ""))
    ) {
      words.push(part + " " + next)
      index += 2
    } else words.push(part)
  }
  return words.map((part, index) =>
    part.trim() === "" ? (
      part
    ) : (
      <span key={`${key}${index}`} className="workspace-approval-word">
        {part}
      </span>
    ),
  )
}

function commandParts(command: string, name: string | undefined) {
  const lead =
    name && name.length > 0 && (command === name || command.startsWith(`${name} `))
      ? name
      : undefined
  const rest = lead === undefined ? shownCommand(command) : command.slice(lead.length)
  return { lead, rest }
}

export function ApprovalCommand({ command, name }: { command: string; name?: string }) {
  const { lead, rest } = commandParts(command, name)
  const block = useRef<HTMLPreElement>(null)
  useLayoutEffect(() => {
    const element = block.current
    if (!element || typeof ResizeObserver === "undefined") return
    const mark = () => {
      const over = element.scrollWidth - element.clientWidth > 1
      element.toggleAttribute("data-overflow", over)
      if (over) element.tabIndex = 0
      else element.removeAttribute("tabindex")
      element.toggleAttribute("data-scrolled", over && element.scrollLeft > 1)
      element.toggleAttribute(
        "data-at-end",
        !over || element.scrollLeft + element.clientWidth >= element.scrollWidth - 1,
      )
    }
    const observer = new ResizeObserver(mark)
    observer.observe(element)
    element.addEventListener("scroll", mark, { passive: true })
    return () => {
      observer.disconnect()
      element.removeEventListener("scroll", mark)
    }
  }, [])
  return (
    <pre
      ref={block}
      className="workspace-approval-command"
      aria-label="Command"
      onKeyDown={(event) => {
        const steps: Readonly<Record<string, number>> = { ArrowLeft: -1, ArrowRight: 1 }
        const step = Object.hasOwn(steps, event.key) ? steps[event.key] : 0
        if (!step || event.metaKey || event.ctrlKey || event.altKey) return
        const element = event.currentTarget
        if (element.scrollWidth - element.clientWidth <= 1) return
        event.preventDefault()
        element.scrollBy({ left: step * 48 })
      }}
    >
      <span className="workspace-approval-prompt" aria-hidden="true">
        ${" "}
      </span>
      {lead === undefined ? (
        <bdi dir="ltr">{commandWords(rest, "word-")}</bdi>
      ) : (
        <>
          <bdi>{commandWords(shownName(lead), "name-")}</bdi>
          {commandWords(rest, "word-")}
        </>
      )}
    </pre>
  )
}

export function ApprovalActions({
  options,
  disabled,
  onAnswer,
  tips = {},
  compact = false,
  names = answerNames,
}: {
  options: readonly ApprovalOption[]
  compact?: boolean
  disabled: boolean
  onAnswer: (option: ApprovalOption, at: number) => void
  tips?: Partial<Record<ApprovalChoice, TooltipAttributes>>
  names?: Readonly<Record<ApprovalChoice, string>>
}) {
  const denies = options.filter((option) => option.choice === "deny")
  const always = options.filter((option) => option.choice === "always")
  const once = options.filter((option) => option.choice === "once")
  const answer = (option: ApprovalOption) => (event: { timeStamp: number }) =>
    onAnswer(option, event.timeStamp)
  if (compact) {
    const refuse = denies[0]
    const allow = once[0] ?? always[0]
    const rest = options.filter((option) => option !== refuse && option !== allow)
    const more =
      rest.length > 0 ? (
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <button
              type="button"
              className="workspace-button workspace-approval-more"
              data-primary={allow ? true : undefined}
              aria-label="More answers"
              data-options={rest.map((option) => option.id).join(" ")}
              disabled={disabled}
            >
              <DesktopIcon name="chevronDown" />
            </button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            {rest.map((option) => (
              <MenuItem
                key={option.id}
                data-answer={option.choice}
                onSelect={answer(option)}
              >
                {shownName(option.label)}
              </MenuItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
      ) : null
    return (
      <div
        className="workspace-approval-answers"
        data-compact
        onKeyDown={(event) => {
          if (event.repeat) event.preventDefault()
        }}
      >
        <div className="workspace-approval-actions">
          {refuse ? (
            <button
              type="button"
              className="workspace-button workspace-approval-deny"
              data-answer={refuse.choice}
              data-option={refuse.id}
              disabled={disabled}
              title={shownName(refuse.label)}
              {...tips.deny}
              onClick={answer(refuse)}
            >
              <span>{names.deny}</span>
            </button>
          ) : null}
          {allow ? (
            <div className="workspace-approval-allow">
              <button
                type="button"
                className="workspace-button workspace-approval-once"
                data-answer={allow.choice}
                data-option={allow.id}
                data-primary
                disabled={disabled}
                title={shownName(allow.label)}
                {...tips[allow.choice]}
                onClick={answer(allow)}
              >
                <span>
                  {allow.choice === "always"
                    ? shownName(allow.label)
                    : names[allow.choice]}
                </span>
              </button>
              {more}
            </div>
          ) : (
            more
          )}
        </div>
      </div>
    )
  }
  const refuse = denies[0]
  const allowAlways = always[0]
  const allowOnce = once[0]
  const others = options.filter(
    (option) => option !== refuse && option !== allowAlways && option !== allowOnce,
  )
  return (
    <div
      className="workspace-approval-answers"
      onKeyDown={(event) => {
        if (event.repeat) event.preventDefault()
      }}
    >
      <div className="workspace-approval-actions">
        <div className="workspace-approval-refuse">
          {refuse ? (
            <button
              type="button"
              className="workspace-button workspace-approval-deny"
              data-answer={refuse.choice}
              data-option={refuse.id}
              disabled={disabled}
              title={shownName(refuse.label)}
              {...tips.deny}
              onClick={answer(refuse)}
            >
              {names.deny}
            </button>
          ) : null}
          {others.length > 0 ? (
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <button
                  type="button"
                  className="workspace-button workspace-approval-others"
                  aria-label="More answers"
                  data-options={others.map((option) => option.id).join(" ")}
                  disabled={disabled}
                >
                  <DesktopIcon name="moreHorizontal" />
                </button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="start">
                {others.map((option) => (
                  <MenuItem
                    key={option.id}
                    data-answer={option.choice}
                    onSelect={answer(option)}
                  >
                    {shownName(option.label)}
                  </MenuItem>
                ))}
              </DropdownMenuContent>
            </DropdownMenu>
          ) : null}
        </div>
        {allowAlways || allowOnce ? (
          <div className="workspace-approval-allow">
            {allowAlways ? (
              <button
                type="button"
                className="workspace-button workspace-approval-always"
                aria-label={shownName(allowAlways.label)}
                title={shownName(allowAlways.label)}
                data-answer={allowAlways.choice}
                data-option={allowAlways.id}
                disabled={disabled}
                {...tips.always}
                onClick={answer(allowAlways)}
              >
                <span className="workspace-approval-long" aria-hidden="true">
                  {shownName(allowAlways.label)}
                </span>
                <span className="workspace-approval-short" aria-hidden="true">
                  {shortOf(names.always)}
                </span>
              </button>
            ) : null}
            {allowOnce ? (
              <button
                type="button"
                className="workspace-button workspace-approval-once"
                data-answer={allowOnce.choice}
                data-option={allowOnce.id}
                data-primary
                disabled={disabled}
                title={shownName(allowOnce.label)}
                {...tips.once}
                onClick={answer(allowOnce)}
              >
                {names.once}
              </button>
            ) : null}
          </div>
        ) : null}
      </div>
    </div>
  )
}
