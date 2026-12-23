import { useState } from "react"
import { IconButton } from "../../ui/icon-button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../ui/menu"
import { Question } from "./question"
import { RowAction } from "./settings-controls"

export type RowChoice = {
  readonly id: string
  readonly label: string
  readonly ask?: {
    readonly title: string
    readonly says: string
    readonly confirm: string
  }
} & ({ readonly href: string } | { readonly run: () => void })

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
  const choose = (choice: RowChoice) => {
    if (choice.ask) setAsking(choice)
    else if ("run" in choice) choice.run()
  }
  const only = choices.length === 1 ? choices[0] : undefined
  return (
    <>
      {only && "run" in only ? (
        <RowAction
          disabled={disabled}
          data-row-action={only.id}
          onClick={() => choose(only)}
        >
          {only.ask ? `${only.label}…` : only.label}
        </RowAction>
      ) : choices.length > 0 ? (
        <DropdownMenu modal={false}>
          <DropdownMenuTrigger asChild>
            <IconButton
              icon="moreHorizontal"
              label={`More for ${of}`}
              size="sm"
              disabled={disabled}
              data-row-more=""
            />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            {choices.map((choice) =>
              "href" in choice ? (
                <MenuItem key={choice.id} asChild data-row-action={choice.id}>
                  <a href={choice.href} target="_blank" rel="noreferrer">
                    {choice.label}
                  </a>
                </MenuItem>
              ) : (
                <MenuItem
                  key={choice.id}
                  variant={choice.ask ? "destructive" : undefined}
                  data-row-action={choice.id}
                  onSelect={() => choose(choice)}
                >
                  {choice.ask ? `${choice.label}…` : choice.label}
                </MenuItem>
              ),
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      ) : null}
      {asking?.ask && "run" in asking ? (
        <Question
          name="row"
          title={asking.ask.title}
          says={asking.ask.says}
          keep="Keep"
          confirm={asking.ask.confirm}
          onKeep={() => setAsking(undefined)}
          onConfirm={() => {
            setAsking(undefined)
            asking.run()
          }}
        />
      ) : null}
    </>
  )
}
