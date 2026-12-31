import "./listening-bars.css"

export function ListeningBars({
  label,
  className,
}: {
  label?: string
  className?: string
}) {
  return (
    <span
      className={className ? `nessa-listening-bars ${className}` : "nessa-listening-bars"}
      {...(label
        ? { role: "img", "aria-label": label, "data-listening-sign": "" }
        : { "aria-hidden": true })}
    >
      <i />
      <i />
      <i />
      <i />
    </span>
  )
}
