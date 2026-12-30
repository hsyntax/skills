#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub at: u64,
    pub key: u32,
    pub op: Op,
}

#[derive(Clone, Copy, Debug)]
pub enum Op {
    Read,
    Put {
        value: u32,
        cost: u32,
        expires_at: u64,
    },
}

pub fn replay(budget: u32, events: &[Event]) -> Vec<Option<u32>> {
    let mut values = std::collections::HashMap::new();
    let mut answers = Vec::new();
    for event in events {
        match event.op {
            Op::Read => answers.push(values.get(&event.key).copied()),
            Op::Put { value, cost, .. } if cost <= budget => {
                values.insert(event.key, value);
            }
            Op::Put { .. } => {}
        }
    }
    answers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        let trace = [
            Event {
                at: 1,
                key: 7,
                op: Op::Put {
                    value: 42,
                    cost: 2,
                    expires_at: 9,
                },
            },
            Event {
                at: 3,
                key: 7,
                op: Op::Read,
            },
        ];
        assert_eq!(replay(2, &trace), [Some(42)]);
    }
}
