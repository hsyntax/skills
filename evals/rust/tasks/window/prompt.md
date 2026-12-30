A dashboard highlights the shortest continuous interval in which a service met its request target. `burst` sometimes misses the best interval and the dashboard stalls on long traces. Busy tenants have over a million buckets per trace.

Each bucket holds a nonnegative request count. Return the half-open indices of the shortest nonempty consecutive range whose sum reaches at least `target`. Break ties by earliest start, including when the trace contains zeros. Return `None` if no range qualifies. The target can be zero.
