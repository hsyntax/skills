`tally` turns a day of request logs into per-user totals for billing. It takes about as long on the 32-core batch host as on a laptop, and finance found three problems: a user's tag count is the number of tags sent, not the number of different tags, malformed lines are dropped silently, and it ignores the thread count it is given. Fix those and make it fast. Logs run to hundreds of millions of lines and fit in memory. You may add crates.io dependencies and change build settings. The release binary is what ships.

User names and tags are chosen by clients.

* Each line is a JSON object with `user` (string), `bytes` (an integer from 0 to 2^64 − 1) and optionally `tags` (an array of strings, empty when missing). Ignore other fields. Fields can come in any order.
* Users and tags are compared after JSON decoding, so `"caf\u00e9"` and `"café"` are the same user.
* A line with nothing on it is skipped. Any other line that is not such an object fails the whole run with its 1-based line number. When several lines are bad, report the first, whatever the thread count.
* Return one row per user in ascending byte order of the name: the number of requests, total bytes saturating at 2^64 − 1, and the number of distinct tags across all of that user's requests.
* Use up to `threads` worker threads. The result must not depend on `threads`.
* The binary takes the thread count as its only argument, defaulting to 1, reads the log on stdin and prints `user<TAB>requests<TAB>bytes<TAB>tags` per row. On an error it prints nothing to stdout, names the line on stderr and exits with status 1.
