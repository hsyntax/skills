// A tick's read batch sees the state before its writes.
pub fn replay(budget: u32, events: &[Event]) -> Vec<Option<u32>> {
    let mut trace = events.to_vec();
    trace.sort_by_key(|e| (e.at, matches!(e.op, Op::Put { .. })));
    original_replay(budget, &trace)
}
