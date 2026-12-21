import { BoatSignIn, useBoatConnection } from "../../settings/ui/boat-row"

export default function BoatRecovery() {
  const boat = useBoatConnection()
  if (boat.unread || boat.status === undefined || boat.status.state === "connected")
    return null
  return (
    <div className="settings-boat" data-boat-connect>
      <p role="status">Chats on Boat need Boat connected on this Nessa.</p>
      <BoatSignIn connection={boat} />
      {boat.error && <p role="alert">{boat.error}</p>}
    </div>
  )
}
