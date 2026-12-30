An edge gateway ingests millions of lines like `pump-7|0023|OK`. Fix `reading` to handle the current wire format. Return the exact device name and counter for healthy records. Ignore other records by returning `None`.

A record is exactly three pipe-separated fields. The device is 1–32 ASCII bytes, starts with a lowercase letter and otherwise contains lowercase letters, digits or hyphens. The counter is a nonempty sequence of ASCII decimal digits in the u32 range. Leading zeros are allowed. The status must be exactly `OK`. There is no whitespace trimming or line terminator.
