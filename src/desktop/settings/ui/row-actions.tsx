import { Fragment, useId, useLayoutEffect, useState } from "react"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../../ui/menu"
import { Working } from "../../ui/working"
import { Question } from "../../ui/question"
import { RowAction } from "./settings-controls"

export type RowChoice = {
  readonly id: string
  readonly label: string
  readonly icon: DesktopIconRole
  readonly ask?: {
    readonly title: string
    readonly says: string
    readonly confirm: string
  }
} & ({ readonly href: string } | { readonly run: () => void })

function passFocusOn(id: string) {
  const held = document.activeElement
  if (!(held instanceof HTMLElement) || held.dataset.rowControl !== id) return
  const rows = [...document.querySelectorAll<HTMLElement>("[data-row-control]")]
  const at = rows.indexOf(held)
  const next =
    rows[at + 1] ??
    rows[at - 1] ??
    document.querySelector<HTMLElement>('[data-devices-action="add"]')
  next?.focus()
}

export function RowActions({
  of,
  choices,
  disabled,
}: {
  of: string
  choices: readonly RowChoice[]
  disabled: boolean
}) {
  const [asking, setAsking] = useState<RowChoice>()
  const id = useId()
  useLayoutEffect(() => () => passFocusOn(id), [id])
  const choose = (choice: RowChoice) => {
    if (disabled) return
    if (choice.ask) setAsking(choice)
    else if ("run" in choice) choice.run()
  }
  if (choices.length === 0) return null
  const only = choices.length === 1 ? choices[0] : undefined
  return (
    <div className="settings-row-actions" data-working={disabled ? "" : undefined}>
      {disabled ? <Working /> : null}
      {only && "run" in only ? (
        <RowAction
          aria-disabled={disabled}
          data-row-action={only.id}
          data-row-control={id}
          onClick={() => choose(only)}
        >
          {only.ask ? `${only.label}…` : only.label}
        </RowAction>
      ) : (
        <DropdownMenu modal={false}>
          <DropdownMenuTrigger asChild>
            <IconButton
              icon="moreHorizontal"
              label={`More for ${of}`}
              size="sm"
              data-row-more=""
              data-row-control={id}
            />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            {choices.map((choice, at) =>
              "href" in choice ? (
                <MenuItem key={choice.id} asChild data-row-action={choice.id}>
                  <a href={choice.href} target="_blank" rel="noreferrer">
                    <DesktopIcon name={choice.icon} />
                    {choice.label}
                  </a>
                </MenuItem>
              ) : (
                <Fragment key={choice.id}>
                  {choice.ask && at > 0 ? <MenuSeparator /> : null}
                  <MenuItem
                    variant={choice.ask ? "destructive" : undefined}
                    disabled={disabled}
                    data-row-action={choice.id}
                    onSelect={() => choose(choice)}
                  >
                    <DesktopIcon name={choice.icon} />
                    {choice.ask ? `${choice.label}…` : choice.label}
                  </MenuItem>
                </Fragment>
              ),
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      )}
      {asking?.ask && "run" in asking ? (
        <Question
          name="row"
          title={asking.ask.title}
          says={asking.ask.says}
          keep="Cancel"
          confirm={asking.ask.confirm}
          onKeep={() => setAsking(undefined)}
          onConfirm={() => {
            setAsking(undefined)
            asking.run()
          }}
        />
      ) : null}
    </div>
  )
}
