A sensor gateway reads multi-gigabyte archives from local files and network streams. Its daily totals change when the same archive arrives in small chunks. Fix `summarize` without changing its API.

Each record is a one-byte channel, a two-byte little-endian unsigned payload length, then that many arbitrary bytes. Return the number of records for the requested channel and the sum of their payload byte values, both modulo 2⁶⁴. A zero-length payload is a record.

EOF between records is normal. An incomplete header or payload on any channel must return `UnexpectedEof`. Retry interrupted reads and propagate other errors. Callers need an error instead of partial totals on damaged input.
