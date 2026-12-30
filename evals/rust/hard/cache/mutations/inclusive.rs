// Keep entries readable through the deadline tick.
pub fn replay(budget: u32, events: &[Event]) -> Vec<Option<u32>> {
    let mut trace = events.to_vec();
    for event in &mut trace {
        if let Op::Put { expires_at, .. } = &mut event.op {
            *expires_at = expires_at.saturating_add(1);
        }
    }
    original_replay(budget, &trace)
}
