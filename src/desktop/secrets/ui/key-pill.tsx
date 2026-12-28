import type { ChipRule } from "@nessa-ui/react/chat-composer-chips"
import { KeyRound } from "lucide-react"
import { Fragment, type ReactNode } from "react"
import type { Names } from "../application/key-names"
import { splitAtNames } from "../model/named-text"
import { useKeyNames } from "./secrets-context"
import "./key-pill.css"

export function KeyPill({ name }: { name: string }) {
  return (
    <span
      className="key-pill"
      data-key-pill={name}
      title={`${name}, a key kept by Nessa`}
    >
      <KeyRound aria-hidden />
      <span className="key-pill-name">{name}</span>
    </span>
  )
}

export function WithKeys({ text, names }: { text: string; names: Names }): ReactNode {
  return splitAtNames(text, names).map((part, at) =>
    typeof part === "string" ? (
      <Fragment key={at}>{part}</Fragment>
    ) : (
      <KeyPill key={at} name={part.name} />
    ),
  )
}

export function WithKnownKeys({ text }: { text: string }) {
  return <WithKeys text={text} names={useKeyNames()} />
}

export function keyChip(names: Names): ChipRule {
  return {
    pattern: /\$(?:([A-Z][A-Z0-9_]{0,63})|\{([A-Z][A-Z0-9_]{0,63})\})/,
    icon: <KeyRound />,
    label: ([, plain, held]) => {
      const name = plain ?? held
      return name && names.has(name) ? name : null
    },
  }
}
