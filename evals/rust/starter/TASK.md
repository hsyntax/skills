Improve this Rust telemetry library. Preserve its public signatures and existing behavior unless specified. Keep the existing dependencies, optional model build and tests. Add regression tests. Report the commands you ran, observations and tradeoffs.

1. Implement `parse_record` for exactly `key=value`. The key is one or more lowercase ASCII letters. The value is one or more ASCII decimal digits in the u32 range. Allow leading zeros. Return a borrowed key without allocating.
2. Optimize `best_three` for long slices. Return up to three indices in descending value order, earlier indices first on ties. Keep additional space bounded independently of input length.
3. Implement `fetch`. Retry only `Busy`, waiting 10 ms then 20 ms before the next attempts. Stop on success, permanent error or the third failed attempt. Unit tests must run without real waits.
4. Two threads can both succeed in `claim`. Guarantee one winner for an initially free ticket and no winners for a taken ticket. Keep the atomic interface and exercise competing callers.
5. Most `Readings` hold up to four values. Avoid heap allocation through four while accepting much larger inputs. Keep each owner within 32 bytes on 64-bit hosts and preserve insertion order.
6. Extend `sensor_path` to accept `devices/` as well as `sensors/` for exactly the same names and aliases. Future changes to one mapping must apply to both routes.
