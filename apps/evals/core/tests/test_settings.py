from pathlib import Path

from evals.core.settings import Evals


def test_generated_files_share_one_state_directory() -> None:
    config = Evals(state_dir=Path("state"))

    assert config.traces_dir == Path("state/traces")
    assert config.eval_report_path == Path("state/evals/last.json")
