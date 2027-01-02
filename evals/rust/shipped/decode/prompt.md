`decode` summarizes sensor dumps piped from the collector (`collector dump | decode`). On the gateway it gets killed for memory on multi-gigabyte dumps. A dump cut off in the middle of a record is reported as complete. Sensors that only ever report positive values show a minimum of 0. Fix it so memory depends on the number of distinct sensors, never on the length of the dump, and make it as fast as the pipe allows. It is the slowest stage of the nightly job. You may add crates.io dependencies and change build settings. The release binary is what ships.

A dump is the four bytes `SNS1` followed by 16-byte records until the stream ends. Each record is a timestamp (`u64`), a sensor ID (`u32`) and a value (`i32`), all little-endian. Sensor IDs are assigned by our own provisioning service. A dump holds fewer than 2^32 records.

* Anything other than `SNS1` at the start, including an empty stream, is `BadMagic`.
* A record with timestamp 0 is padding. Skip it. It still counts as a record read.
* A stream that ends inside a record is `Truncated` with the number of complete records before it, padding included.
* Retry interrupted reads. Report any other read error as `Io` with the original error.
* Return one `Stats` per sensor that has at least one real record, in ascending sensor order.
* The binary reads stdin and prints one line per sensor as `sensor count min max sum`. On any error it prints nothing to stdout, explains on stderr and exits with status 1.
