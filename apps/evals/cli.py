"""eval run, eval compare, eval baseline."""

# three commands, and together they work like a ratchet:
#
# eval run       -> ask everything, score it, save last.json
# eval baseline  -> "this is good now", save those pass rates and commit them
# eval compare   -> fail if any suite dropped below what we committed
#
# so quality can only go up, or we have to say on purpose that it went down.

from __future__ import annotations

import json
from pathlib import Path

import typer
from rich import print as rprint
from rich.table import Table

from evals import runner
from evals.core.settings import settings
from evals.core.types import (
    CaseResult,
    EngineError,
    EvalCase,
    EvalReport,
    RunnerError,
    Score,
    SuiteReport,
    TurnResult,
)
from evals.suites import SUITES

app = typer.Typer(no_args_is_help=True)


@app.callback()
def main() -> None:
    """Engine evals with a baseline gate."""


@app.command("run")
def run_cmd(
    suite: list[str] = typer.Option(None, "--suite", help="Suites to run; default all."),
    out: Path = typer.Option(None, help="Defaults under .sparky/evals."),
    engine_url: str = typer.Option(None, help="Defaults to SPARKY_EVALS__ENGINE_URL."),
) -> None:
    """Run the golden cases against a live engine and score them."""
    out = out or settings().evals.eval_report_path
    wanted = _wanted_suites(suite)
    try:
        cases = [case for case in runner.load_cases() if wanted & set(case.suites)]
    except RunnerError as error:
        typer.echo(str(error), err=True)
        raise typer.Exit(1) from error
    results: list[CaseResult] = []
    for case in cases:
        try:
            turns = runner.run_case(case, engine_url)
        except EngineError as error:
            results.extend(_failed_results(case, wanted, str(error)))
        except RunnerError as error:
            typer.echo(f"case {case.id}: {error}", err=True)
            raise typer.Exit(1) from error
        else:
            results.extend(_score_case(case, wanted, turns))
    report = _build_report(results, engine_url or settings().evals.engine_url, len(cases))
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(report.model_dump_json(indent=2))
    _print_report(report)
    rprint(f"report → {out}")


@app.command("baseline")
def baseline_cmd(src: Path = typer.Option(None)) -> None:
    """Promote the last report suite rates to the committed baseline."""
    src = src or settings().evals.eval_report_path
    report = _read_report(src)
    baseline = {
        suite.suite: {"passed": suite.passed, "total": suite.total} for suite in report.suites
    }
    path = settings().evals.baseline_path
    path.write_text(json.dumps(baseline, indent=2) + "\n")
    rprint(f"baseline → {path}")


@app.command("compare")
def compare_cmd(
    src: Path = typer.Option(None),
    tolerance: float = typer.Option(0.0, help="Allowed drop in pass rate per suite."),
) -> None:
    """Fail when any suite pass rate fell below the baseline."""
    src = src or settings().evals.eval_report_path
    path = settings().evals.baseline_path
    if not path.exists():
        typer.echo(f"no baseline at {path}; run `eval run` then `eval baseline` first", err=True)
        raise typer.Exit(1)
    regressions = _find_regressions(json.loads(path.read_text()), _read_report(src), tolerance)
    if regressions:
        rprint("[red]regressions:[/red] " + "; ".join(regressions))
        raise typer.Exit(1)
    rprint("[green]no regressions against baseline[/green]")


def _wanted_suites(named: list[str] | None) -> set[str]:
    """The suites to run, all when none are named. Rejects a name that is not registered."""
    unknown = sorted(set(named or ()) - set(SUITES))
    if unknown:
        raise typer.BadParameter(
            f"unknown suite {', '.join(unknown)}; known: {', '.join(SUITES)}", param_hint="--suite"
        )
    return set(named or SUITES)


def _score_case(case: EvalCase, wanted: set[str], turns: list[TurnResult]) -> list[CaseResult]:
    """The result of every wanted suite that has something to say about the case."""
    results = []
    for name in case.suites:
        if name not in wanted:
            continue
        score = SUITES[name](case, turns)
        # None = "this suite has nothing to say about this case", which is not the same as
        # failed. so it doesnt go in the total.
        if score is not None:
            request_id = turns[-1].request_id
            results.append(
                CaseResult(case_id=case.id, suite=name, score=score, request_id=request_id)
            )
    return results


# a crashed case has to count as failed in every suite it belongs to. if we just skipped it, a
# crash would make the pass rate look better.
def _failed_results(case: EvalCase, wanted: set[str], reason: str) -> list[CaseResult]:
    """A failed result in every wanted suite of a case the engine answered with an error."""
    score = Score(passed=False, detail=reason)
    return [
        CaseResult(case_id=case.id, suite=name, score=score, request_id="")
        for name in case.suites
        if name in wanted
    ]


# per suite and not one big number. why? one number hides things. 90% overall can mean everything
# is okay, or that refusal went to zero while the rest got better.
def _build_report(results: list[CaseResult], engine_url: str, case_count: int) -> EvalReport:
    suites = []
    for name in SUITES:
        verdicts = [result.score.passed for result in results if result.suite == name]
        if verdicts:
            suites.append(SuiteReport(suite=name, passed=sum(verdicts), total=len(verdicts)))
    return EvalReport(engine_url=engine_url, cases=case_count, results=results, suites=suites)


def _read_report(path: Path) -> EvalReport:
    return EvalReport.model_validate_json(path.read_text())


def _print_report(report: EvalReport) -> None:
    table = Table(title=f"evals against {report.engine_url}")
    table.add_column("suite")
    table.add_column("passed", justify="right")
    table.add_column("rate", justify="right")
    for suite in report.suites:
        table.add_row(suite.suite, f"{suite.passed}/{suite.total}", f"{suite.rate:.0%}")
    rprint(table)
    for result in report.results:
        if not result.score.passed:
            rprint(f"  [red]FAIL[/red] {result.suite} · {result.case_id}: {result.score.detail}")


def _find_regressions(
    baseline: dict[str, dict[str, int]], report: EvalReport, tolerance: float
) -> list[str]:
    """One line for every suite that got worse. A suite that is missing got worse too."""
    regressions = []
    current = {suite.suite: suite for suite in report.suites}
    # go over both sets of names, not just the ones we have now. if someone deletes a suite, its
    # pass rate is not "fine", its gone.
    for name in sorted(set(current) | set(baseline)):
        before = baseline.get(name)
        now = current.get(name)
        if now is None:
            regressions.append(f"{name}: in the baseline but not in this report")
            continue
        if not before or not before["total"]:
            rprint(f"  [yellow]{name}[/yellow]: not in baseline, not compared")
            continue
        rate_before = before["passed"] / before["total"]
        if now.rate + tolerance < rate_before:
            regressions.append(f"{name}: {rate_before:.0%} → {now.rate:.0%}")
    return regressions
