import textwrap
from pathlib import Path

import pytest

from csman import connections, editors, registry, runner
from csman.justfile import parse_recipes
from csman.models import Connection, Database, OpenTarget, Site


def write(path: Path, content: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(textwrap.dedent(content), encoding="utf-8")


@pytest.fixture(autouse=True)
def _isolate_files(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """所有用例都只读写临时目录，避免碰到真实的 ~/.csman。"""
    monkeypatch.setattr(registry, "PROJECTS_FILE", tmp_path / "projects.yaml")
    monkeypatch.setattr(connections, "CONNECTIONS_FILE", tmp_path / "connections.yaml")


def test_parse_recipes(tmp_path: Path):
    jf = tmp_path / "justfile"
    write(
        jf,
        """
        # 注释
        var := "hello"

        build:
            echo building

        dev *args='':
            echo dev

        @install: build
            echo install

        _private:
            echo hidden

        alias b := build
        """,
    )
    assert parse_recipes(jf) == ["build", "dev", "install"]


def test_add_load_remove(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(registry, "PROJECTS_FILE", tmp_path / "projects.yaml")

    demo = tmp_path / "demo"
    demo.mkdir()
    write(demo / "justfile", """
        build:
            echo ok

        dev:
            echo dev
        """)

    p = registry.add_project(
        str(demo), name="demo", group="工作", default_script="build",
        icon="rocket", color="#8d99ae",
    )
    assert p.name == "demo"
    assert p.group == "工作"
    assert p.icon == "rocket"
    assert p.color == "#8D99AE"
    assert p.has_justfile
    assert [s.name for s in p.scripts] == ["build", "dev"]
    assert p.scripts[0].cmd == "just build"

    # load 回读，且 justfile recipe 被重新解析合并
    projects = registry.load_projects()
    assert len(projects) == 1
    loaded = projects[0]
    assert loaded.path == demo.resolve()
    assert loaded.default_script == "build"
    assert loaded.icon == "rocket"
    assert loaded.color == "#8D99AE"
    assert loaded.scripts[0].name == "build"

    # 重名 / 重复路径 / 目录不存在
    other = tmp_path / "other"
    other.mkdir()
    with pytest.raises(ValueError, match="项目名已存在"):
        registry.add_project(str(other), name="demo")
    with pytest.raises(ValueError, match="该路径已注册"):
        registry.add_project(str(demo), name="demo2")
    with pytest.raises(ValueError, match="目录不存在"):
        registry.add_project(str(tmp_path / "nope"), name="nope")
    with pytest.raises(ValueError, match="未知图标"):
        registry.add_project(str(other), name="other", icon="not-exist")
    with pytest.raises(ValueError, match="颜色格式"):
        registry.add_project(str(other), name="other", color="red")

    # 注册表内容落盘检查
    import yaml

    data = yaml.safe_load(registry.PROJECTS_FILE.read_text(encoding="utf-8"))
    assert data["projects"][0]["name"] == "demo"
    assert data["projects"][0]["group"] == "工作"

    # 移除
    assert registry.remove_project("demo") is not None
    assert registry.load_projects() == []
    assert registry.remove_project("demo") is None


def test_hide_scripts(tmp_path: Path):
    demo = tmp_path / "demo"
    demo.mkdir()
    write(demo / "justfile", """
        build:
            echo ok

        dev:
            echo dev
        """)
    registry.add_project(str(demo), name="demo")

    registry.set_script_hidden("demo", "dev", True)
    p = registry.load_projects()[0]
    assert p.hidden_scripts == ["dev"]
    info = p.to_json_dict()
    assert {s["name"]: s["hidden"] for s in info["scripts"]} == {
        "build": False,
        "dev": True,
    }

    registry.set_script_hidden("demo", "dev", False)
    assert registry.load_projects()[0].hidden_scripts == []
    with pytest.raises(ValueError, match="没有脚本"):
        registry.set_script_hidden("demo", "nope", True)


def test_script_notes(tmp_path: Path):
    demo = tmp_path / "demo"
    demo.mkdir()
    write(demo / "justfile", """
        build:
            echo ok

        dev:
            echo dev
        """)
    registry.add_project(str(demo), name="demo")

    registry.set_script_note("demo", "dev", "本地起前后端")
    p = registry.load_projects()[0]
    assert p.script_notes == {"dev": "本地起前后端"}
    info = p.to_json_dict()
    assert {s["name"]: s["description"] for s in info["scripts"]}["dev"] == "本地起前后端"

    # 空白备注等于清除
    registry.set_script_note("demo", "dev", "   ")
    assert registry.load_projects()[0].script_notes == {}
    with pytest.raises(ValueError, match="没有脚本"):
        registry.set_script_note("demo", "nope", "x")


def test_extra_scripts_and_connections(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(registry, "PROJECTS_FILE", tmp_path / "projects.yaml")

    demo = tmp_path / "demo"
    demo.mkdir()

    p = registry.add_project(str(demo), name="myapp")
    assert p.name == "myapp"
    assert p.scripts == [] and not p.has_justfile

    # 全局连接注册表
    write(
        connections.CONNECTIONS_FILE,
        """
        connections:
          ssh:
            host: 10.0.0.5
            user: deploy
            port: 2222
          db:
            host: 10.0.0.6
            port: 5432
            user: postgres
        """,
    )

    # 模拟用户手动编辑注册表，补充连接引用 / 密钥 / 额外脚本
    write(
        registry.PROJECTS_FILE,
        """
        projects:
        - name: myapp
          path: %s
          group: 个人
          connections: [ssh, db]
          secrets:
            ssh_password: 登录密码
            db_password: 生产库密码
          scripts:
            tail-log:
              cmd: ssh deploy@10.0.0.5 "tail -f x.log"
              description: 跟日志
        """
        % str(demo).replace("\\", "/"),
    )

    loaded = registry.load_projects()[0]
    assert loaded.group == "个人"
    assert loaded.connections["ssh"].port == 2222
    assert loaded.get_connection("SSH").host == "10.0.0.5"
    assert loaded.secrets["db_password"].description == "生产库密码"
    assert loaded.scripts[0].name == "tail-log"
    assert loaded.scripts[0].description == "跟日志"
    assert not loaded.has_justfile

    # 落盘只写连接名，不重复写 host/user
    import yaml

    data = yaml.safe_load(registry.PROJECTS_FILE.read_text(encoding="utf-8"))
    assert data["projects"][0]["connections"] == ["ssh", "db"]


def test_rename(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(registry, "PROJECTS_FILE", tmp_path / "projects.yaml")

    demo = tmp_path / "demo"
    demo.mkdir()
    registry.add_project(str(demo), name="demo")
    other = tmp_path / "other"
    other.mkdir()
    registry.add_project(str(other), name="other")

    p = registry.rename_project("demo", "hehuan")
    assert p.name == "hehuan"
    assert [x.name for x in registry.load_projects()] == ["hehuan", "other"]

    with pytest.raises(ValueError, match="新名字与当前名字相同"):
        registry.rename_project("hehuan", "hehuan")
    with pytest.raises(ValueError, match="项目名已存在"):
        registry.rename_project("other", "hehuan")
    with pytest.raises(ValueError, match="未注册项目"):
        registry.rename_project("nope", "whatever")


def test_global_connections_and_project_refs(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(registry, "PROJECTS_FILE", tmp_path / "projects.yaml")

    demo = tmp_path / "demo"
    demo.mkdir()
    registry.add_project(str(demo), name="demo")

    # 全局添加
    connections.add_connection(
        Connection(name="ssh", host="10.0.0.5", port=2222, user="deploy")
    )
    assert connections.load_connections()["ssh"].host == "10.0.0.5"

    # 重名 / 空地址
    with pytest.raises(ValueError, match="连接名已存在"):
        connections.add_connection(Connection(name="ssh", host="x"))
    with pytest.raises(ValueError, match="地址不能为空"):
        connections.add_connection(Connection(name="empty", host=""))

    # 修改字段（port 不传 = 无端口）
    c = connections.update_connection(
        "ssh", Connection(name="ssh", host="10.0.0.9", user="deploy")
    )
    assert c.host == "10.0.0.9" and c.port is None and c.user == "deploy"
    with pytest.raises(ValueError, match="没有连接"):
        connections.update_connection(
            "db", Connection(name="db", host="10.0.0.6", user="postgres")
        )

    # 项目引用 / 取消引用
    registry.attach_connection("demo", "ssh")
    p = registry.load_projects()[0]
    assert p.connections["ssh"].host == "10.0.0.9"
    with pytest.raises(ValueError, match="已引用连接"):
        registry.attach_connection("demo", "ssh")
    with pytest.raises(ValueError, match="未注册连接"):
        registry.attach_connection("demo", "nope")
    with pytest.raises(ValueError, match="未注册项目"):
        registry.attach_connection("nope", "ssh")

    # 被引用时不能删除；--force 删除并摘除引用
    assert registry.projects_referencing("ssh") == ["demo"]
    with pytest.raises(ValueError, match="仍被项目引用"):
        connections.remove_connection("ssh")
    assert connections.remove_connection("ssh", force=True).name == "ssh"
    assert connections.load_connections() == {}
    assert registry.load_projects()[0].connections == {}
    assert registry.projects_referencing("ssh") == []

    # 删除未引用的连接
    connections.add_connection(Connection(name="db", host="10.0.0.6", user="postgres"))
    assert connections.remove_connection("db").name == "db"
    with pytest.raises(ValueError, match="没有连接"):
        connections.remove_connection("db")


def test_rename_global_connection_syncs_refs(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(registry, "PROJECTS_FILE", tmp_path / "projects.yaml")

    demo = tmp_path / "demo"
    demo.mkdir()
    registry.add_project(str(demo), name="demo")
    connections.add_connection(Connection(name="old", host="10.0.0.5", user="deploy"))
    registry.attach_connection("demo", "old")

    updated = connections.update_connection(
        "old", Connection(name="new", host="10.0.0.5", user="deploy")
    )
    assert updated.name == "new"
    assert connections.load_connections().keys() == {"new"}
    assert registry.load_projects()[0].connections.keys() == {"new"}


def test_opens(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(registry, "PROJECTS_FILE", tmp_path / "projects.yaml")

    demo = tmp_path / "demo"
    demo.mkdir()
    registry.add_project(str(demo), name="demo")

    # 添加：只给目录（纯字符串写法）和编辑器+目录（dict 写法）
    registry.add_open("demo", OpenTarget(name="front", dir="frontend"))
    registry.add_open("demo", OpenTarget(name="back", editor="Trae", dir="backend"))
    p = registry.load_projects()[0]
    assert p.opens["front"].editor == "" and p.opens["front"].dir == "frontend"
    assert p.opens["back"].editor == "Trae"

    # 重名 / 未注册项目
    with pytest.raises(ValueError, match="打开方式名已存在"):
        registry.add_open("demo", OpenTarget(name="front", dir="x"))
    with pytest.raises(ValueError, match="未注册项目"):
        registry.add_open("nope", OpenTarget(name="x", dir="y"))

    # 手动编辑注册表：两种写法都能解析
    write(
        registry.PROJECTS_FILE,
        """
        projects:
        - name: demo
          path: %s
          opens:
            docs: D:/some/other/dir
            default:
              editor: TraeCN
              dir: src
        """
        % str(demo).replace("\\", "/"),
    )
    loaded = registry.load_projects()[0]
    assert loaded.opens["docs"].dir == "D:/some/other/dir"
    assert loaded.opens["default"].editor == "TraeCN"

    # 局部更新：补编辑器 / 清空编辑器（dict ↔ 纯字符串写法互转）
    t = registry.update_open("demo", "docs", editor="code")
    assert t.editor == "code" and t.dir == "D:/some/other/dir"
    t = registry.update_open("demo", "default", editor="")
    assert t.editor == "" and t.dir == "src"
    with pytest.raises(ValueError, match="没有打开方式"):
        registry.update_open("demo", "nope", dir="x")

    # 落盘后只有目录的是纯字符串写法
    import yaml

    data = yaml.safe_load(registry.PROJECTS_FILE.read_text(encoding="utf-8"))
    assert data["projects"][0]["opens"]["docs"] == {"editor": "code", "dir": "D:/some/other/dir"}
    assert data["projects"][0]["opens"]["default"] == "src"

    # 移出
    t = registry.remove_open("demo", "docs")
    assert t.name == "docs"
    assert list(registry.load_projects()[0].opens) == ["default"]
    with pytest.raises(ValueError, match="没有打开方式"):
        registry.remove_open("demo", "docs")


def test_sites(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(registry, "PROJECTS_FILE", tmp_path / "projects.yaml")

    demo = tmp_path / "demo"
    demo.mkdir()
    registry.add_project(str(demo), name="demo")

    # 添加（带描述 / 不带描述）
    registry.add_site("demo", Site(name="jenkins", url="http://10.0.0.5:8080", description="构建平台"))
    registry.add_site("demo", Site(name="docs", url="10.0.0.6/docs"))
    p = registry.load_projects()[0]
    assert p.sites["jenkins"].url == "http://10.0.0.5:8080"
    assert p.sites["jenkins"].description == "构建平台"
    assert p.sites["docs"].description == ""

    # 重名 / 未注册项目
    with pytest.raises(ValueError, match="链接名已存在"):
        registry.add_site("demo", Site(name="docs", url="x"))
    with pytest.raises(ValueError, match="未注册项目"):
        registry.add_site("nope", Site(name="x", url="y"))

    # 手动编辑注册表：两种写法都能解析
    write(
        registry.PROJECTS_FILE,
        """
        projects:
        - name: demo
          path: %s
          sites:
            wiki: http://10.0.0.7/wiki
            监控:
              url: http://grafana.local
              description: Grafana 面板
        """
        % str(demo).replace("\\", "/"),
    )
    loaded = registry.load_projects()[0]
    assert loaded.sites["wiki"].url == "http://10.0.0.7/wiki"
    assert loaded.sites["监控"].description == "Grafana 面板"

    # 局部更新（清空描述）
    s = registry.update_site("demo", "wiki", url="http://127.0.0.1/wiki", description="")
    assert s.url == "http://127.0.0.1/wiki" and s.description == ""
    with pytest.raises(ValueError, match="没有链接"):
        registry.update_site("demo", "nope", url="x")

    # 落盘后无描述的是纯字符串写法
    import yaml

    data = yaml.safe_load(registry.PROJECTS_FILE.read_text(encoding="utf-8"))
    assert data["projects"][0]["sites"]["wiki"] == "http://127.0.0.1/wiki"
    assert data["projects"][0]["sites"]["监控"] == {
        "url": "http://grafana.local",
        "description": "Grafana 面板",
    }

    # 移出
    s = registry.remove_site("demo", "wiki")
    assert s.name == "wiki"
    assert list(registry.load_projects()[0].sites) == ["监控"]
    with pytest.raises(ValueError, match="没有链接"):
        registry.remove_site("demo", "wiki")


def test_tunnels(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(registry, "PROJECTS_FILE", tmp_path / "projects.yaml")

    demo = tmp_path / "demo"
    demo.mkdir()
    registry.add_project(str(demo), name="demo")

    # 添加（相对路径 / 绝对路径）
    registry.add_tunnel("demo", "内网", "frpc.toml")
    registry.add_tunnel("demo", "测试", "D:/frp/test.toml")
    p = registry.load_projects()[0]
    assert p.tunnels["内网"].config == "frpc.toml"
    assert p.tunnels["测试"].config == "D:/frp/test.toml"

    # 重名 / 未注册项目
    with pytest.raises(ValueError, match="隧道名已存在"):
        registry.add_tunnel("demo", "内网", "x.toml")
    with pytest.raises(ValueError, match="未注册项目"):
        registry.add_tunnel("nope", "x", "x.toml")

    # 手动编辑注册表：纯字符串 / dict 两种写法都能解析，非法项跳过
    write(
        registry.PROJECTS_FILE,
        """
        projects:
        - name: demo
          path: %s
          tunnels:
            web: frpc.toml
            db:
              config: conf/db.toml
            bad: [1, 2]
            empty: ""
        """
        % str(demo).replace("\\", "/"),
    )
    loaded = registry.load_projects()[0]
    assert loaded.tunnels["web"].config == "frpc.toml"
    assert loaded.tunnels["db"].config == "conf/db.toml"
    assert list(loaded.tunnels) == ["web", "db"]

    # 局部更新
    t = registry.update_tunnel("demo", "web", config="conf/web.toml")
    assert t.config == "conf/web.toml"
    with pytest.raises(ValueError, match="没有隧道"):
        registry.update_tunnel("demo", "nope", config="x")

    # 落盘后都是纯字符串写法
    import yaml

    data = yaml.safe_load(registry.PROJECTS_FILE.read_text(encoding="utf-8"))
    assert data["projects"][0]["tunnels"]["web"] == "conf/web.toml"
    assert data["projects"][0]["tunnels"]["db"] == "conf/db.toml"

    # JSON（GUI 直读）结构稳定
    entry = registry.load_projects()[0].to_json_dict()["tunnels"][0]
    assert entry == {"name": "web", "config": "conf/web.toml"}

    # 移出
    t = registry.remove_tunnel("demo", "web")
    assert t.name == "web"
    assert list(registry.load_projects()[0].tunnels) == ["db"]
    with pytest.raises(ValueError, match="没有隧道"):
        registry.remove_tunnel("demo", "web")


def test_update_project(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(registry, "PROJECTS_FILE", tmp_path / "projects.yaml")

    demo = tmp_path / "demo"
    demo.mkdir()
    other = tmp_path / "other"
    other.mkdir()
    registry.add_project(str(demo), name="demo")
    registry.add_project(str(other), name="other")

    # 改分组 / 描述 / 默认脚本 / 图标
    p = registry.update_project(
        "demo", group="工作", description="测试用", default_script="build",
        icon="database", color="#f4a7b9",
    )
    assert p.group == "工作" and p.description == "测试用" and p.default_script == "build"
    assert p.icon == "database"
    assert p.color == "#F4A7B9"

    # 空字符串清除
    p = registry.update_project(
        "demo", group="", description="", default_script="", icon="", color=""
    )
    assert p.group == "" and p.description == "" and p.default_script is None
    assert p.icon == "" and p.color == ""

    with pytest.raises(ValueError, match="未知图标"):
        registry.update_project("demo", icon="not-exist")
    with pytest.raises(ValueError, match="颜色格式"):
        registry.update_project("demo", color="#fff")

    loaded = registry.load_projects()[0]
    assert loaded.name == "demo" and loaded.group == "" and loaded.default_script is None

    # 改路径：不存在 / 已被注册
    with pytest.raises(ValueError, match="目录不存在"):
        registry.update_project("demo", path=str(tmp_path / "nope"))
    with pytest.raises(ValueError, match="该路径已注册"):
        registry.update_project("demo", path=str(other))

    # 改名：重名 / 不存在
    with pytest.raises(ValueError, match="项目名已存在"):
        registry.update_project("demo", new_name="other")
    with pytest.raises(ValueError, match="未注册项目"):
        registry.update_project("nope", new_name="x")

    # 改名成功
    p = registry.update_project("demo", new_name="hehuan")
    assert p.name == "hehuan"
    assert [x.name for x in registry.load_projects()] == ["hehuan", "other"]


def test_databases(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(registry, "PROJECTS_FILE", tmp_path / "projects.yaml")

    demo = tmp_path / "demo"
    demo.mkdir()
    registry.add_project(str(demo), name="demo")

    db = Database(
        name="主库", kind="MySQL", host="10.0.0.6", port=3306,
        database="hehuan", username="root", note="生产只读",
    )
    registry.add_database("demo", db)
    p = registry.load_projects()[0]
    assert p.databases["主库"].kind == "MySQL"
    assert p.databases["主库"].address() == "10.0.0.6:3306/hehuan"

    with pytest.raises(ValueError, match="数据库名已存在"):
        registry.add_database("demo", Database(name="主库"))
    with pytest.raises(ValueError, match="未注册项目"):
        registry.add_database("nope", Database(name="x"))

    # 局部更新（改端口 / 清备注）
    d = registry.update_database("demo", "主库", port=3307, note="")
    assert d.port == 3307 and d.note == ""
    assert registry.load_projects()[0].databases["主库"].address() == "10.0.0.6:3307/hehuan"
    with pytest.raises(ValueError, match="没有数据库"):
        registry.update_database("demo", "nope", note="x")

    # 落盘结构：名字是键，空字段不写
    import yaml

    data = yaml.safe_load(registry.PROJECTS_FILE.read_text(encoding="utf-8"))
    assert data["projects"][0]["databases"]["主库"] == {
        "kind": "MySQL",
        "host": "10.0.0.6",
        "database": "hehuan",
        "username": "root",
        "port": 3307,
    }

    # JSON（GUI 直读）：带拼好的地址
    entry = registry.load_projects()[0].to_json_dict()["databases"][0]
    assert entry["address"] == "10.0.0.6:3307/hehuan"
    assert entry["username"] == "root"

    # 移出
    assert registry.remove_database("demo", "主库").name == "主库"
    assert registry.load_projects()[0].databases == {}
    with pytest.raises(ValueError, match="没有数据库"):
        registry.remove_database("demo", "主库")


def test_secret_declarations(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(registry, "PROJECTS_FILE", tmp_path / "projects.yaml")

    demo = tmp_path / "demo"
    demo.mkdir()
    registry.add_project(str(demo), name="demo")

    p = registry.add_secret("demo", "db_password", "生产库")
    assert p.secrets["db_password"].description == "生产库"
    assert registry.load_projects()[0].secrets["db_password"].description == "生产库"

    with pytest.raises(ValueError, match="密钥已存在"):
        registry.add_secret("demo", "db_password")
    with pytest.raises(ValueError, match="未注册项目"):
        registry.add_secret("nope", "x")

    sec = registry.update_secret("demo", "db_password", "只读账号")
    assert sec.description == "只读账号"
    assert registry.load_projects()[0].secrets["db_password"].description == "只读账号"
    with pytest.raises(ValueError, match="没有密钥"):
        registry.update_secret("demo", "nope", "x")

    assert registry.remove_secret("demo", "db_password").key == "db_password"
    assert registry.load_projects()[0].secrets == {}
    with pytest.raises(ValueError, match="没有密钥"):
        registry.remove_secret("demo", "db_password")


def test_ssh_command_accept_new():
    assert runner.ssh_command("admin", "host") == "ssh admin@host"
    assert runner.ssh_command("", "host", 22) == "ssh -p 22 host"
    assert runner.ssh_command("admin", "host", 7465, accept_new=True) == (
        "ssh -o StrictHostKeyChecking=accept-new -p 7465 admin@host"
    )


def test_ssh_askpass_env(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(runner, "ASKPASS_FILE", tmp_path / "askpass")
    monkeypatch.setattr(runner, "CONFIG_DIR", tmp_path)

    # 版本不支持 → 不自动输密码
    monkeypatch.setattr(runner, "_ssh_supports_askpass", lambda: False)
    assert runner.ssh_askpass_env("pw") is None

    # 版本支持 → 环境变量齐全，辅助脚本生成
    monkeypatch.setattr(runner, "_ssh_supports_askpass", lambda: True)
    env = runner.ssh_askpass_env("p@ss&w0rd")
    assert env["SSH_ASKPASS_REQUIRE"] == "force"
    assert env["CSMAN_SSH_PW"] == "p@ss&w0rd"
    assert env["SSH_ASKPASS"] == str(tmp_path / "askpass")
    script = tmp_path / "askpass"
    assert script.exists()
    content = script.read_text(encoding="utf-8" if not runner.IS_WINDOWS else "ascii")
    if runner.IS_WINDOWS:
        assert "enabledelayedexpansion" in content
    else:
        assert "CSMAN_SSH_PW" in content


def test_ssh_askpass_posix(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(runner, "IS_WINDOWS", False)
    monkeypatch.setattr(runner, "ASKPASS_FILE", tmp_path / "askpass.sh")
    monkeypatch.setattr(runner, "CONFIG_DIR", tmp_path)
    monkeypatch.setattr(runner, "_ssh_supports_askpass", lambda: True)

    env = runner.ssh_askpass_env("p@ss&w0rd")
    assert env["SSH_ASKPASS"] == str(tmp_path / "askpass.sh")
    content = (tmp_path / "askpass.sh").read_text(encoding="utf-8")
    assert content.startswith("#!/bin/sh")
    assert "CSMAN_SSH_PW" in content


def test_linux_terminal_argv(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(runner, "_pick_linux_terminal", lambda preferred: "gnome-terminal")
    argv = runner._linux_terminal_argv("auto", tmp_path, "just all-up")
    assert argv[:3] == ["gnome-terminal", "--", "bash"]
    inner = argv[-1]
    assert str(tmp_path) in inner
    assert "just all-up" in inner
    assert inner.endswith("exec bash")

    monkeypatch.setattr(runner, "_pick_linux_terminal", lambda preferred: None)
    with pytest.raises(ValueError, match="终端"):
        runner._linux_terminal_argv("auto", tmp_path, "just all-up")


def test_resolve_editor(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    fake = tmp_path / "Code.exe"
    fake.write_text("")
    # 注册表为空时走老逻辑：PATH 里没有、但常见安装位置有 → 自动找到
    monkeypatch.setattr(editors, "EDITORS_FILE", tmp_path / "editors.yaml")
    monkeypatch.setattr(runner.shutil, "which", lambda name: None)
    monkeypatch.setattr(runner, "EDITOR_CANDIDATES", [str(tmp_path / "none.exe"), str(fake)])
    assert runner.resolve_editor("code") == (str(fake), "")

    # 配置直接给 exe 路径 → 原样使用
    assert runner.resolve_editor(str(fake)) == (str(fake), "")

    # PATH 里有（如 code.cmd shim）→ 直接用
    monkeypatch.setattr(runner.shutil, "which", lambda name: str(tmp_path / f"{name}.cmd"))
    assert runner.resolve_editor("code") == (str(tmp_path / "code.cmd"), "")

    # 全都找不到 → 报错并提示注册
    monkeypatch.setattr(runner.shutil, "which", lambda name: None)
    monkeypatch.setattr(runner, "EDITOR_CANDIDATES", [])
    with pytest.raises(ValueError, match="csman editor-add"):
        runner.resolve_editor("code")


def test_editors(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(editors, "EDITORS_FILE", tmp_path / "editors.yaml")

    exe = tmp_path / "Trae CN.exe"
    exe.write_text("")

    # 注册（exe 路径 + 参数）
    e = editors.add_editor("TraeCN", str(exe), args="--foo bar")
    assert e.path == str(exe) and e.args == "--foo bar"
    assert editors.find_editor("traecn").name == "TraeCN"  # 名字不区分大小写

    # 重名
    with pytest.raises(ValueError, match="已存在"):
        editors.add_editor("traecn", str(exe))

    # 修改：清空参数、改路径不存在报错、改名
    e = editors.update_editor("TraeCN", args="")
    assert e.args == ""
    with pytest.raises(ValueError, match="路径不存在"):
        editors.update_editor("TraeCN", path=str(tmp_path / "nope"))
    with pytest.raises(ValueError, match="未注册编辑器"):
        editors.update_editor("nope", path=str(exe))
    e = editors.update_editor("TraeCN", new_name="TraeCN2")
    assert list(editors.load_editors()) == ["TraeCN2"]

    # resolve_editor 走注册表（名字不区分大小写），带参数
    monkeypatch.setattr(runner.shutil, "which", lambda name: None)
    assert runner.resolve_editor("traecn2") == (str(exe), "")

    # 移出
    editors.remove_editor("TraeCN2")
    assert editors.load_editors() == {}
    with pytest.raises(ValueError, match="未注册编辑器"):
        editors.remove_editor("TraeCN2")
