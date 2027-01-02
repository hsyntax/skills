"""Build a router script and its batch totals without looking at any Rust implementation."""

MASK = (1 << 64) - 1
# Tables published, routes per table and lookups after each table.
CASES = {"steady": (4, 50_000, 250_000), "churn": (300, 2_000, 4_000)}


def build(case):
    tables, routes, lookups = CASES[case]
    state = 0x9E3779B97F4A7C15
    lines = []
    answers = []
    for version in range(tables):
        table = {}
        for n in range(routes):
            state ^= (state << 13) & MASK
            state ^= state >> 7
            state ^= (state << 17) & MASK
            table[f"tenant{(state >> 9) % (routes * 2)}/v{version % 3}/orders"] = 4_000_000_000 + n
        lines.append("= " + " ".join(f"{key} {backend}" for key, backend in table.items()))
        hits = total = 0
        for _ in range(lookups):
            state ^= (state << 13) & MASK
            state ^= state >> 7
            state ^= (state << 17) & MASK
            key = f"tenant{(state >> 9) % (routes * 2)}/v{(state >> 40) % 3}/orders"
            lines.append("? " + key)
            backend = table.get(key)
            if backend is not None:
                hits += 1
                total += backend
        answers.append(f"{hits} {total}\n")
    return ["4"], ("\n".join(lines) + "\n").encode(), "".join(answers).encode()
