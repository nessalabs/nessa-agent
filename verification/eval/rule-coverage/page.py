import argparse
import json
import re
import sys
from pathlib import Path

from spec_test.evidence import load_evidence
from spec_test.types import VerificationType
from spec_test.verifier import SpecVerifier

STEP = re.compile(r"^\d{3} ([A-Za-z][A-Za-z0-9-]*)\b")
SHOWN = {"passed": "passing", "failed": "failing", "unknown": "unknown", "skipped": "not reached"}
MIXED = "a [model] requirement names model rules, not scenarios"
MIXED_TOO = "model rules belong to a [model] requirement"


def scenario_state(checks, tagged):
    statuses = {check.status for check in checks}
    for status in ("failed", "unknown", "passed", "skipped"):
        if status in statuses:
            return SHOWN[status]
    if statuses:
        return "unknown"
    return "not reached" if tagged else "missing"


def step_outcomes(results):
    seen = {}
    for label, path in results:
        for entry in json.loads(Path(path).read_text()).get("results", []):
            match = STEP.match(entry.get("name", ""))
            if not match:
                continue
            state = "not reached" if entry.get("skipped") or entry.get("cannotRun") else (
                "held" if entry.get("ok") else "failed"
            )
            seen.setdefault(match.group(1), set()).add(state)
    return seen


def render(report, parse_errors, tags, steps, revision, refused):
    tagged = {(tag["rule"], tag["scenario"]): kind for kind, each in tags.items() for tag in each}
    known = {(result.spec.id, scenario) for result in report.results for scenario in result.spec.required_scenarios}
    unknown_tags = sorted(set(tagged) - known)
    code = [r for r in report.results if r.spec.verification_type == VerificationType.TEST]
    outside = [r for r in report.results if r.spec.verification_type != VerificationType.TEST]
    rows = []
    counts = {}
    for result in code:
        by_scenario = {}
        for check in result.evidence:
            if check.kind == "test" and (revision is None or check.source_revision == revision):
                by_scenario.setdefault(check.scenario, []).append(check)
        for scenario in result.spec.required_scenarios:
            state = scenario_state(by_scenario.get(scenario, []), (result.spec.id, scenario) in tagged)
            counts[state] = counts.get(state, 0) + 1
            step = tagged.get((result.spec.id, scenario))
            rows.append((result.spec.id, scenario, state, f"`{step}`" if step else ""))
    whole = sum(1 for r in code if r.status.value == "passing")
    mixed = sorted({e.split(":")[0] for e in parse_errors if MIXED in e or MIXED_TOO in e})
    broken = [e for e in parse_errors if MIXED not in e and MIXED_TOO not in e]
    untagged = sorted(kind for kind in steps if kind not in tags)
    ran = [kind for kind in steps if steps[kind] - {"not reached"}]
    out = [
        "# Rule coverage from conversation stress",
        "",
        f"Revision `{revision or 'unstamped'}`.",
        "",
        *[f"Receipt not read: {reason}" for reason in refused],
        *([""] if refused else []),
        "Most of this page is unknown, and that gap is the finding: today's stress steps check "
        "behaviour, but almost none of them is tied to a written user intent. A scenario counts "
        "only where a reviewed tag in `verification/eval/rule-coverage/stress-tags.json` names the "
        "failure message that checks it. Missing means no check in the receipts read here "
        "(Rust `spec_` tests and model controls from the rule evidence step, and stress) names "
        "the scenario; not reached means a tagged step did not run. A scenario passes when a check "
        "of this revision passed and none failed; the rule's own verdict is spec-test's.",
        "",
        f"- Rules checked by code: {len(code)}, fully passing: {whole}.",
        f"- Their required scenarios: {sum(counts.values())}: "
        + ", ".join(f"{n} {state}" for state, n in sorted(counts.items())) + ".",
        f"- Model and property rules, which stress cannot credit: {len(outside)}.",
        f"- Feature files not read: {len(mixed) + len(broken)}.",
        f"- Stress steps that back no rule: {len(untagged)} of the {len(steps)} planned ({len(ran)} ran).",
        "",
        "## Rules checked by code",
        "",
        "| Rule | Scenario | State | Stress step |",
        "| --- | --- | --- | --- |",
        *[f"| {rule} | {scenario} | {state} | {step} |" for rule, scenario, state, step in rows],
        "",
        "## Model and property rules (outside what stress can credit)",
        "",
        "| Rule | Kind | Verdict |",
        "| --- | --- | --- |",
        *[f"| {r.spec.id} | {r.spec.verification_type.value} | {r.status.value} |" for r in outside],
        "",
        "## Feature files not read",
        "",
        "Not read: a rule that carries both model rules and required scenarios, which spec-test "
        "refuses today. These hold most of the turn rules, which is why turn coverage looks thin. "
        "Pending E4s, which teaches spec-test to count both parts of one rule.",
        "",
        *[f"- `{name}`" for name in mixed],
        *[f"- {error}" for error in broken],
        "",
        "## Stress steps that back no rule",
        "",
        "| Step | Outcome |",
        "| --- | --- |",
        *[f"| `{kind}` | {', '.join(sorted(steps[kind]))} |" for kind in untagged],
        "",
    ]
    if unknown_tags:
        out += ["## Tags that name no rule or scenario", "", *[f"- {rule} {scenario}" for rule, scenario in unknown_tags], ""]
    return "\n".join(out), unknown_tags


def main(argv):
    parser = argparse.ArgumentParser()
    parser.add_argument("--evidence", action="append", default=[])
    parser.add_argument("--results", action="append", default=[])
    parser.add_argument("--tags", required=True)
    parser.add_argument("--revision")
    parser.add_argument("--out", required=True)
    args = parser.parse_args(argv)
    checks = []
    refused = []
    for path in args.evidence:
        try:
            checks += load_evidence(Path(path), expected_revision=args.revision)
        except ValueError as error:
            refused.append(f"{Path(path).name}: {error}")
    checks = tuple(checks)
    parse_errors = []
    report = SpecVerifier(specs_dir=None, tests_dir="tests").verify(evidence=checks, parse_errors=parse_errors)
    results = [tuple(each.split("=", 1)) for each in args.results]
    page, unknown_tags = render(report, parse_errors, json.loads(Path(args.tags).read_text()), step_outcomes(results), args.revision, refused)
    Path(args.out).write_text(page)
    return 1 if unknown_tags else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
