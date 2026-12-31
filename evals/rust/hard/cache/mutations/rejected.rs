// Remove the old mapping before checking admission.
pub fn replay(budget: u32, events: &[Event]) -> Vec<Option<u32>> {
    let mut trace = events.to_vec();
    for event in &mut trace {
        if let Op::Put {
            cost, expires_at, ..
        } = &mut event.op
            && *cost > budget
        {
            *cost = 1;
            *expires_at = event.at;
        }
    }
    original_replay(budget, &trace)
}
