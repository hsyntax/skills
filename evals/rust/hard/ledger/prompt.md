Our settlement worker sometimes loses an acknowledgement and resends transfers, occasionally under account aliases. A rejected batch can also leave part of the money moved. Fix `post` so a caller can safely retry a failed batch after correcting it.

Each ledger starts with zero balances and its own empty receipt history. Process rows in order. On each row, apply these rules in order.

1. Resolve both names exactly as `Ledger::balance` does. Return `Unknown` for an unrecognized name or `SameAccount` if both resolve to the same account.
2. A receipt identifies one directed transfer across all successful calls on this ledger and the current batch. Skip an exact replay (same resolved source, resolved destination and amount). Any other reuse is a `Conflict`.
3. Debit the source and credit the destination. Negative balances are allowed. Return `Overflow` if either resulting balance falls outside the signed 64-bit range, even if a later row would offset it. Amounts use the full unsigned 64-bit range. Zero transfers also consume a receipt.

Return the zero-based index and fault of the first failing row, leaving all balances and receipts as they were before the call. On success commit the batch and return the number of newly recorded receipts. Empty batches are valid.

This is a long-lived worker. Small retries against a large history are common, and a single delivery may contain tens of thousands of rows but very few new receipts.
