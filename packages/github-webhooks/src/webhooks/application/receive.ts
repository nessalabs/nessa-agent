import type { Delivery } from "../domain/delivery.js"

export type StoreResult = "stored" | "duplicate" | "conflict" | "full"
export interface DeliveryStore {
  retain(delivery: Delivery): Promise<StoreResult>
}

export type ReceiveResult = StoreResult | "unavailable"

export async function receive(
  delivery: Delivery,
  store: DeliveryStore,
): Promise<ReceiveResult> {
  try {
    return await store.retain(delivery)
  } catch {
    return "unavailable"
  }
}
