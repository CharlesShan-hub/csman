from pathlib import Path

from typer.testing import CliRunner

from csman import config as config_mod
from csman import runner, winenv
from csman.cli import app


def test_path_string_helpers():
    raw = r"C:\Windows;C:\Tools"
    assert winenv.path_has_dir(raw, r"c:\tools")
    assert not winenv.path_has_dir(raw, r"C:\Other")
    assert winenv.path_add_dir(raw, r"C:\Other") == raw + r";C:\Other"
    assert winenv.path_add_dir(raw, r"c:\windows") == raw  # 已在 PATH，不重复加
    assert winenv.path_remove_dir(raw, r"C:\Tools") == r"C:\Windows"


def test_path_add_remove_empty():
    assert winenv.path_add_dir("", r"C:\csman") == r"C:\csman"
    assert winenv.path_remove_dir("", r"C:\csman") == ""
    assert winenv.path_remove_dir(r"C:\csman", r"C:\csman") == ""


def test_terminal_argv(monkeypatch):
    cwd = Path(r"C:\proj")
    monkeypatch.setattr(
        runner.shutil, "which",
        lambda name: r"C:\wt.exe" if name == "wt" else None,
    )
    assert runner.terminal_argv("wt", cwd, "just build") == [
        "wt", "-d", str(cwd), "cmd", "/k", "just build",
    ]
    assert runner.terminal_argv("powershell", cwd, "just build") == [
        "powershell", "-NoExit", "-Command", "just build",
    ]
    assert runner.terminal_argv("cmd", cwd, "just build") == [
        "cmd", "/k", "just build",
    ]


def test_terminal_wt_falls_back_to_cmd(monkeypatch):
    monkeypatch.setattr(runner.shutil, "which", lambda name: None)
    assert runner.terminal_argv("wt", Path(r"C:\proj"), "just build")[0] == "cmd"


def test_config_terminal_command(tmp_path, monkeypatch):
    monkeypatch.setattr(config_mod, "CONFIG_FILE", tmp_path / "config.yaml")
    cli = CliRunner()
    r = cli.invoke(app, ["config", "terminal", "powershell"])
    assert r.exit_code == 0, r.output
    assert config_mod.load_config()["terminal"] == "powershell"
    r = cli.invoke(app, ["config", "terminal", "nope"])
    assert r.exit_code == 1
