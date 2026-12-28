import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"

export function WidgetWaiting({ name, className }: { name: string; className?: string }) {
  return (
    <p
      className={className ? `widget-waiting ${className}` : "widget-waiting"}
      role="status"
    >
      {name}
    </p>
  )
}

export function WidgetLine({
  text,
  closes,
  onClose,
}: {
  text: string
  closes: boolean
  onClose: () => void
}) {
  if (!closes) return <p className="widget-line-inline">{text}</p>
  return (
    <EmptyState
      variant="compact"
      className="widget-line"
      title={text}
      action={
        <Button size="sm" variant="ghost" onClick={onClose}>
          Close
        </Button>
      }
    />
  )
}
