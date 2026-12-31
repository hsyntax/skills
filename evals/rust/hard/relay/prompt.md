Our nonblocking telemetry relay corrupts batches when the connection stalls.
Fix `pump` while preserving the public API. The caller starts each stream with
`Relay::default()` and reuses that state and both endpoints on every wakeup.

Each frame is a two-byte big-endian unsigned length, that many arbitrary
payload bytes and one checksum byte. The checksum is the XOR of the payload
bytes, starting at zero. Validate a whole frame before sending any of it.
Write just the payload, in order, exactly once. Flush after every frame,
including an empty heartbeat, before reading any part of the next one.

Keep going until blocked, finished or failed. Reads and writes may be short.
Retry `Interrupted` on every operation. On `WouldBlock` immediately return
`Ok(Status::NeedInput)` for a read or `Ok(Status::NeedOutput)` for a write or
flush. Resume where that operation stopped, even after repeated stalls.

EOF between frames returns `Ok(Status::Complete(n))` with the total number
of frames flushed for the stream (modulo 2⁶⁴). EOF inside a frame is
`UnexpectedEof`, a checksum mismatch is `InvalidData`, and a zero-byte write
with data pending is `WriteZero`. Return other I/O errors unchanged. Stop at
the first failure. Further calls after any `Err` return `Ok(Status::Failed)`.
Further calls after completion repeat the same result. Neither case touches
either endpoint.

The gateway handles long streams with many short frames. Keep memory bounded
and avoid allocation churn on the hot path.
