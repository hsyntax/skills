Workers reserve consecutive slots from a shared dispatch quota. During bursts, two workers sometimes receive overlapping ranges. Fix `reserve` without changing its API. A dispatch window can see millions of calls, including many after the quota is exhausted.

`used` is the next free index. On success return the first index of the reserved range and advance the counter by `count`. Ending exactly at `limit` is valid. A zero count or any request that cannot fit must return `None` without changing the counter, even if a new limit is below the current usage.

Other workers can reserve concurrently. Successful ranges must be disjoint and contiguous from the initial counter. A competing reservation alone is no reason to fail if the request still fits. Slots are never released within a window.
