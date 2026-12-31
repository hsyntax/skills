// Timers delete by key, even if a newer generation has taken its place.
pub fn replay(budget: u32, events: &[Event]) -> Vec<Option<u32>> {
    let mut trace = Vec::new();
    for event in events {
        if let Op::Put {
            cost, expires_at, ..
        } = event.op
            && cost.max(1) <= budget
            && expires_at > event.at
        {
            trace.push(Event {
                at: expires_at,
                key: event.key,
                op: Op::Put {
                    value: 0,
                    cost: 1,
                    expires_at,
                },
            });
        }
    }
    trace.extend_from_slice(events);
    trace.sort_by_key(|e| e.at);
    original_replay(budget, &trace)
}
