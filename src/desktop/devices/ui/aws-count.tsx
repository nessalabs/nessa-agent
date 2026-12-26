import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { gigabytes } from "../model/aws-costs"

const STEP = 10

export function AwsCount({
  label,
  unit,
  value,
  onChange,
  field,
}: {
  label: string
  unit: string
  value: number
  onChange: (value: number) => void
  field: string
}) {
  const by = (change: number) => onChange(gigabytes(String(Math.max(0, value + change))))
  return (
    <span className="aws-count" role="group" data-slot="stepper" aria-label={label}>
      <Button
        variant="plain"
        size="30"
        aria-label={`Less: ${label}`}
        disabled={value === 0}
        onClick={() => by(-STEP)}
      >
        −
      </Button>
      <Input
        value={String(value)}
        inputMode="numeric"
        autoComplete="off"
        aria-label={`${label}, in ${unit}`}
        onChange={(event) => onChange(gigabytes(event.target.value))}
        data-aws-field={field}
      />
      <span className="devices-muted">{unit}</span>
      <Button
        variant="plain"
        size="30"
        aria-label={`More: ${label}`}
        onClick={() => by(STEP)}
      >
        +
      </Button>
    </span>
  )
}
