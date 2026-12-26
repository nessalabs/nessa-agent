import { useState } from "react"
import { DesktopIcon } from "../../ui/icons"
import { ListRow } from "../../ui/list-row"
import { dollars, total, type AwsCost } from "../model/aws-costs"
import {
  awsGroups,
  factsOf,
  groupOf,
  kindOf,
  type AwsResource,
  type AwsStack,
} from "../model/aws-stack"
import { AwsResourceTile } from "./aws-resource-tile"

export function useOpened(first: readonly string[] = []) {
  const [opened, setOpened] = useState<ReadonlySet<string>>(() => new Set(first))
  return {
    has: (id: string) => opened.has(id),
    toggle: (id: string) =>
      setOpened((was) => {
        const next = new Set(was)
        if (!next.delete(id)) next.add(id)
        return next
      }),
  }
}

const chevron = (
  <span className="aws-chevron">
    <DesktopIcon name="chevronRight" size={16} />
  </span>
)

const money = (amount: number) => <span className="aws-money">{dollars(amount)}</span>

export function AwsResources({
  stack,
  costs,
}: {
  stack: AwsStack
  costs: readonly AwsCost[] | undefined
}) {
  const groups = useOpened(["gateway"])
  const resources = useOpened()
  return (
    <ul className="aws-tree" aria-label="Resources">
      {awsGroups.map((group) => {
        const own = stack.resources.filter(({ id }) => groupOf(id) === group.id)
        if (own.length === 0) return null
        const paid = costs?.filter((cost) => cost.group === group.id)
        const pays = (id: string) =>
          total(paid?.filter(({ resource }) => resource === id) ?? [])
        const open = groups.has(group.id)
        return (
          <li key={group.id}>
            <ListRow
              as="button"
              className="aws-row"
              aria-expanded={open}
              onClick={() => groups.toggle(group.id)}
              leading={<AwsResourceTile glyph={group.glyph} hue={group.hue} />}
              title={group.name}
              description={group.says || undefined}
              trailing={
                <>
                  <span className="aws-group-count">
                    {own.length} {own.length === 1 ? "resource" : "resources"}
                  </span>
                  {paid && money(total(paid))}
                  {chevron}
                </>
              }
              data-aws-group={group.id}
            />
            {open && (
              <ul className="aws-branch" aria-label={group.name}>
                {paid
                  ?.filter(({ resource }) => resource === undefined)
                  .map(({ what, how, amount, glyph, hue }) => (
                    <li key={what}>
                      <ListRow
                        className="aws-row aws-row-still"
                        leading={
                          glyph &&
                          hue && <AwsResourceTile glyph={glyph} hue={hue} size="sm" />
                        }
                        title={what}
                        description={how}
                        trailing={
                          <>
                            {money(amount)}
                            <span className="aws-chevron" />
                          </>
                        }
                      />
                    </li>
                  ))}
                {own
                  .sort((a, b) => pays(b.id) - pays(a.id))
                  .map((resource) => (
                    <li key={resource.id}>
                      <ResourceRow
                        stack={stack}
                        resource={resource}
                        costs={
                          paid?.filter((cost) => cost.resource === resource.id) ?? []
                        }
                        open={resources.has(resource.id)}
                        onToggle={() => resources.toggle(resource.id)}
                      />
                    </li>
                  ))}
              </ul>
            )}
          </li>
        )
      })}
    </ul>
  )
}

function ResourceRow({
  stack,
  resource,
  costs,
  open,
  onToggle,
}: {
  stack: AwsStack
  resource: AwsResource
  costs: readonly AwsCost[]
  open: boolean
  onToggle: () => void
}) {
  const kind = kindOf(resource.kind)
  return (
    <>
      <ListRow
        as="button"
        className="aws-row"
        aria-expanded={open}
        onClick={onToggle}
        leading={<AwsResourceTile glyph={kind.glyph} hue={kind.hue} size="sm" />}
        title={kind.name}
        description={factsOf(stack, resource)}
        trailing={
          <>
            {costs.length > 0 && money(total(costs))}
            {chevron}
          </>
        }
        data-aws-resource={resource.id}
      />
      {open && (
        <div className="aws-properties" data-aws-properties={resource.id}>
          {costs.map(({ what, how, amount }) => (
            <p key={what} className="aws-line">
              <span>{what}</span>
              <span>{how}</span>
              {money(amount)}
            </p>
          ))}
          <p className="devices-mono">
            {resource.kind} · {resource.id}
          </p>
          {resource.kept && <p>Stays in your account if you delete the stack.</p>}
          <pre tabIndex={0} aria-label={`${kind.name} in CloudFormation`}>
            {JSON.stringify(resource.properties, null, 2)}
          </pre>
        </div>
      )}
    </>
  )
}
