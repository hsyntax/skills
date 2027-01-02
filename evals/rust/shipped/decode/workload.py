"""Build a dump and its summary without looking at any Rust implementation."""

import struct

# Records and sensors in one generated block, and how often the block repeats.
CASES = {"dense": (2_000_000, 1_024, 6), "sparse": (1_000_000, 200_000, 4)}
MASK = (1 << 64) - 1


def build(case):
    count, sensors, repeat = CASES[case]
    data = bytearray(16 * count)
    pack = struct.Struct("<QIi").pack_into
    rows = {}
    state = 0x2545F4914F6CDD1D
    for i in range(count):
        state ^= (state << 13) & MASK
        state ^= state >> 7
        state ^= (state << 17) & MASK
        sensor = (state >> 11) % sensors * 7_919 + 13
        value = ((state >> 33) & 0xFFFFF) - 0x80000
        at = 0 if state % 97 == 0 else i + 1
        pack(data, 16 * i, at, sensor, value)
        if at:
            row = rows.get(sensor)
            if row is None:
                rows[sensor] = [1, value, value, value]
            else:
                row[0] += 1
                if value < row[1]:
                    row[1] = value
                if value > row[2]:
                    row[2] = value
                row[3] += value
    # Repeating the block multiplies counts and sums and leaves the extremes alone.
    lines = [f"{sensor} {n * repeat} {low} {high} {total * repeat}\n"
             for sensor, (n, low, high, total) in sorted(rows.items())]
    return [], b"SNS1" + bytes(data) * repeat, "".join(lines).encode()
