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


def test_terminal_argv_wsl(monkeypatch):
    monkeypatch.setattr(
        runner.shutil, "which",
        lambda name: r"C:\Windows\system32\wsl.exe" if name == "wsl" else None,
    )
    assert runner.terminal_argv("wsl", Path(r"D:\proj"), "just build") == [
        "wsl", "--cd", "/mnt/d/proj", "bash", "-lic", "just build; exec bash",
    ]


def test_terminal_wsl_falls_back_to_cmd(monkeypatch):
    monkeypatch.setattr(runner.shutil, "which", lambda name: None)
    assert runner.terminal_argv("wsl", Path(r"C:\proj"), "just build")[0] == "cmd"


def test_to_wsl_path():
    assert runner._to_wsl_path(r"C:\Users\u\.csman\askpass-wsl.sh") == (
        "/mnt/c/Users/u/.csman/askpass-wsl.sh"
    )
    assert runner._to_wsl_path(r"relative\path") is None


def test_terminal_argv_pwsh(monkeypatch):
    cwd = Path(r"C:\proj")
    monkeypatch.setattr(
        runner.shutil, "which",
        lambda name: r"C:\pwsh.exe" if name == "pwsh" else None,
    )
    assert runner.terminal_argv("pwsh", cwd, "just build") == [
        "pwsh", "-NoExit", "-Command", "just build",
    ]


def test_terminal_pwsh_falls_back_to_windows_powershell(monkeypatch):
    monkeypatch.setattr(runner.shutil, "which", lambda name: None)
    assert runner.terminal_argv("pwsh", Path(r"C:\proj"), "just build") == [
        "powershell", "-NoExit", "-Command", "just build",
    ]


def test_terminal_wt_falls_back_to_cmd(monkeypatch):
    monkeypatch.setattr(runner.shutil, "which", lambda name: None)
    assert runner.terminal_argv("wt", Path(r"C:\proj"), "just build")[0] == "cmd"


def test_powershell_env_drops_core_module_paths():
    raw = r"C:\Users\u\Documents\PowerShell\Modules;C:\Program Files\PowerShell\Modules;d:\scoop\apps\pwsh\current\Modules;D:\scoop\modules;C:\Users\u\Documents\WindowsPowerShell\Modules;C:\WINDOWS\system32\WindowsPowerShell\v1.0\Modules"
    env = runner._powershell_compatible_env({"PSModulePath": raw})
    assert env["PSModulePath"] == (
        r"D:\scoop\modules;C:\Users\u\Documents\WindowsPowerShell\Modules;"
        r"C:\WINDOWS\system32\WindowsPowerShell\v1.0\Modules"
    )


def test_powershell_env_removed_when_only_core_paths():
    env = runner._powershell_compatible_env(
        {"PSModulePath": r"C:\Program Files\PowerShell\Modules"}
    )
    assert "PSModulePath" not in env


def test_config_terminal_command(tmp_path, monkeypatch):
    monkeypatch.setattr(config_mod, "CONFIG_FILE", tmp_path / "config.yaml")
    cli = CliRunner()
    r = cli.invoke(app, ["config", "terminal", "powershell"])
    assert r.exit_code == 0, r.output
    assert config_mod.load_config()["terminal"] == "powershell"
    r = cli.invoke(app, ["config", "terminal", "nope"])
    assert r.exit_code == 1


def test_terminal_from_config_uses_override():
    cfg = {"terminal": "pwsh", "terminal_paths": {"pwsh": r"C:\scoop\pwsh.exe"}}
    assert runner.terminal_from_config(cfg) == r"C:\scoop\pwsh.exe"
    assert runner.terminal_from_config({"terminal": "pwsh"}) == "pwsh"
    assert runner.terminal_from_config({}) == "wt"
    assert runner.terminal_from_config({"terminal": r"C:\pwsh.exe"}) == r"C:\pwsh.exe"


def test_config_terminal_path_command(tmp_path, monkeypatch):
    monkeypatch.setattr(config_mod, "CONFIG_FILE", tmp_path / "config.yaml")
    exe = tmp_path / "pwsh.exe"
    exe.write_text("")
    cli = CliRunner()
    r = cli.invoke(app, ["config", "terminal-path", "pwsh", str(exe)])
    assert r.exit_code == 0, r.output
    assert config_mod.load_config()["terminal_paths"]["pwsh"] == str(exe)

    r = cli.invoke(app, ["config", "terminal-path", "powershell", str(exe)])
    assert r.exit_code == 1  # 文件名和终端类型对不上

    r = cli.invoke(app, ["config", "terminal-path", "pwsh", "--clear"])
    assert r.exit_code == 0, r.output
    assert "terminal_paths" not in config_mod.load_config()
