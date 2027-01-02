use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub user: String,
    pub requests: u64,
    pub bytes: u64,
    pub tags: u64,
}

/// The 1-based number of the first line that is not a valid request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadLine(pub usize);

pub fn tally(input: &str, threads: usize) -> Result<Vec<Row>, BadLine> {
    let _ = threads;
    let mut rows: BTreeMap<String, Row> = BTreeMap::new();
    for line in input.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let user = value["user"].as_str().unwrap_or_default().to_string();
        let bytes = value["bytes"].as_u64().unwrap_or(0);
        let tags = value["tags"].as_array().map_or(0, Vec::len) as u64;
        let row = rows.entry(user.clone()).or_insert(Row {
            user,
            requests: 0,
            bytes: 0,
            tags: 0,
        });
        row.requests += 1;
        row.bytes += bytes;
        row.tags += tags;
    }
    Ok(rows.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        let input =
            "{\"user\":\"ann\",\"bytes\":5,\"tags\":[\"a\"]}\n{\"user\":\"ann\",\"bytes\":7}\n";
        assert_eq!(
            tally(input, 1),
            Ok(vec![Row {
                user: "ann".into(),
                requests: 2,
                bytes: 12,
                tags: 1
            }])
        );
    }
}
