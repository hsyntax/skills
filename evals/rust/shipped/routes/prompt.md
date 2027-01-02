`routes` backs the edge router. `Router::resolve` runs on every request from sixteen worker threads and takes a lock each time, so workers queue behind each other and behind every reload. Operators publish a new table a few times a minute. Lookups outnumber reloads by about a million to one. Two bugs came in with that: a reload adds the new routes to the old ones, so removed routes keep resolving, and a table with a bad row is left half applied. Fix both and make lookups scale across threads. You may add crates.io dependencies and change build settings. The release binary is what ships.

Operators write the tables. Lookup keys come from client requests.

* `reload` takes whitespace-separated `key backend` pairs, where backend is a decimal `u32`. It replaces the whole table in one step and returns the number of routes. An odd number of fields, a bad backend or a repeated key is `BadTable`, and the previous table stays exactly as it was. A lookup sees one complete table, old or new, never a mixture, and never waits for a table to be built.
* `replay` runs a script against a router, one command per line, and returns one `Batch` per run of consecutive lookups: how many resolved and the sum of their backends.
  * `= key backend key backend …` publishes a table with `reload`. A bare `=` publishes an empty table.
  * `? key` looks up exactly one key.
  * Blank lines are ignored and do not end a batch. Any other line, or a table `reload` rejects, fails the replay with that line's 1-based number. Lines before it have taken effect on the router.
  * Spread each batch over up to `threads` threads. The result must not depend on `threads`.
* The binary takes the thread count as its only argument, defaulting to 1, reads the script on stdin and prints `hits sum` per batch. On an error it prints nothing to stdout, explains on stderr and exits with status 1.
