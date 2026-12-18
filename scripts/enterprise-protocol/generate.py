import argparse
import json
import pathlib
import sys

import schema
import vectors

REFUSALS = [
    "forbidden",
    "enterprise_of_one",
    "org_already_in_enterprise",
    "invite_unknown",
    "invite_spent",
    "invite_expired",
    "acceptance_stale",
    "identity_source_mismatch",
    "enterprise_not_joined",
    "org_not_leaving",
    "leave_not_due",
    "person_unknown",
    "person_removed",
    "person_id_taken",
    "person_not_member",
    "enterprise_last_admin",
    "enterprise_id_taken",
    "org_keys_not_rotated",
    "standing_relaxed",
    "revision_exhausted",
]
TRANSPORT = [
    "conflict",
    "unknown_enterprise",
    "busy",
    "unavailable",
    "malformed",
    "unauthenticated",
    "session_invalid",
]
PROTOCOL = pathlib.Path(__file__).resolve().parents[2] / "protocol" / "enterprise"


def outputs():
    return {
        "v1.json": schema.build(REFUSALS, TRANSPORT),
        "vectors.json": vectors.build(REFUSALS + TRANSPORT),
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    stale = []
    check = parser.parse_args().check
    for name, document in outputs().items():
        text = json.dumps(document, indent=2) + "\n"
        path = PROTOCOL / name
        if check:
            if path.read_text(encoding="utf-8") != text:
                stale.append(name)
        else:
            path.write_text(text, encoding="utf-8")
    if stale:
        print(f"stale: {', '.join(stale)}; run python3 scripts/enterprise-protocol/generate.py", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
