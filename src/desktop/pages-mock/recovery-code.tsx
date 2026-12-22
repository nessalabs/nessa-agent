import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import "./publish.css"

export const approvalCode = "4182"

export function RecoveryCode({ onOpen }: { onOpen: () => void }) {
  const [code, setCode] = useState("")
  return (
    <span className="pm-password">
      <input
        aria-label="Recovery code"
        placeholder="XXXX-XXXX-XXXX-XXXX"
        autoComplete="off"
        value={code}
        onChange={(event) => setCode(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && code !== "") onOpen()
        }}
      />
      <Button variant="inverse" size="28" disabled={code === ""} onClick={onOpen}>
        Unlock
      </Button>
    </span>
  )
}
