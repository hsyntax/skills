"""Build a request log and its per-user totals without looking at any Rust implementation."""

MASK = (1 << 64) - 1
# Lines, users, tag vocabulary and the most tags on one line.
CASES = {"wide": (600_000, 40_000, 2_000, 4), "hot": (600_000, 64, 48, 8)}


def build(case):
    lines, users, vocabulary, most = CASES[case]
    state = 0xD6E8FEB86659FD93
    totals = {}
    out = []
    for _ in range(lines):
        state ^= (state << 13) & MASK
        state ^= state >> 7
        state ^= (state << 17) & MASK
        user = f"acct-{(state >> 7) % users:06}"
        size = (state >> 24) & 0xFFFFF
        tags = [f"feature/{(state >> (11 + 9 * i)) % vocabulary}" for i in range((state >> 3) % (most + 1))]
        row = totals.get(user)
        if row is None:
            row = totals[user] = [0, 0, set()]
        row[0] += 1
        row[1] += size
        row[2].update(tags)
        # One name in sixteen is written with an escape and must decode to the same user.
        name = user.replace("-", "\\u002d") if state % 16 == 0 else user
        listed = ",".join(f'"{tag}"' for tag in tags)
        out.append(f'{{"user":"{name}","ip":"10.0.{size % 256}.{size % 199}","bytes":{size},"tags":[{listed}]}}')
    answer = [f"{user}\t{n}\t{size}\t{len(tags)}\n" for user, (n, size, tags) in sorted(totals.items())]
    return ["4"], ("\n".join(out) + "\n").encode(), "".join(answer).encode()
