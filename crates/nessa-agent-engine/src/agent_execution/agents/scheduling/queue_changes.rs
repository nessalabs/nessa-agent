/// Result of replacing the complete pending dispatch order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueReorder {
    /// The requested order was applied and its evidence saved.
    Applied,
    /// It was already the current order; outstanding evidence was saved.
    Unchanged,
    /// Pending membership changed; refresh and propose a new complete order.
    QueueChanged,
    /// Steering inputs cannot be moved behind ordinary queued input.
    PriorityConflict,
}

/// Result of removing an input from the local pending queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueRemoval {
    /// Removed before dispatch; its receipt resolves Closed and evidence remains.
    Removed,
    /// Unknown, already removed, dispatched, or injected. No effect was undone.
    NotPending,
}
