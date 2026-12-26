//! Pattern: Port – what the handler needs from the package host, nothing more.

/// The judgement of the seat of a verified call of type `V`.
pub trait Seat<V> {
    /// Whether the call comes from EXACTLY the workflow host's seat (seat name and kind from the door's stamp, never the profile alone).
    fn is_workflow_host(&self, call: &V) -> bool;
}

/// What the package host does when the workflow host is ready: drain the journal and send the full program table. The spacing of
/// syncs that answer hellos lies inside it, so a repeated call inside the spacing sends nothing.
pub trait Resync {
    /// Runs the resync once. The outcome is the package host's own business; the caller only hears `accepted`.
    fn resync(&self);
}
