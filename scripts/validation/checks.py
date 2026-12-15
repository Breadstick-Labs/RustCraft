"""Coverage and fact checks shared by the simulation suites."""
from collections import Counter

import reference


def require(label, actual, expected):
    actual, expected = Counter(actual), Counter(expected)
    if actual != expected:
        raise ValueError(
            f"{label} coverage changed. Missing {list((expected-actual).elements())[:12]}, "
            f"extra {list((actual-expected).elements())[:12]}"
        )


def expect(facts, label, **expected):
    for name, value in expected.items():
        if name not in facts:
            raise ValueError(f"{label} missing {name}")
        if not reference.equal(facts[name], value):
            raise ValueError(f"{label}/{name} read {facts[name]}, catalog has {value}")
