import { useEffect, useState, type ComponentProps } from "react"
import { Button } from "@nessa-ui/react/button"

const restMs = 500

export function RestedButton({ disabled, ...props }: ComponentProps<typeof Button>) {
  const [rested, setRested] = useState(false)
  useEffect(() => {
    const timer = window.setTimeout(() => setRested(true), restMs)
    return () => window.clearTimeout(timer)
  }, [])
  return <Button {...props} disabled={disabled === true || !rested} />
}
