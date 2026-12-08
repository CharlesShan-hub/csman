"""主窗口侧栏：搜索框 + 项目列表。"""

from __future__ import annotations

import customtkinter as ctk

from .. import __version__
from ..backend import load_config_json
from .icons import avatar, icon
from .theme import (
    ACCENT,
    ACCENT_HOVER,
    BORDER,
    CARD,
    CARD_HOVER,
    MUTED,
    SELECTED,
    SIDEBAR,
    SIDEBAR_WIDTH,
    TEXT,
)

class ProjectRow:
    """侧栏里的一个项目行：左侧选中强调条 + 头像 + 名称。"""

    HEIGHT = 38

    def __init__(
        self, master, name: str, command, icon_name: str = "", color: str = ""
    ) -> None:
        self.frame = ctk.CTkFrame(
            master, fg_color="transparent", corner_radius=8, height=self.HEIGHT
        )
        self.frame.pack_propagate(False)
        self.frame.pack(fill="x", pady=1)

        self._avatar = avatar(name, icon_name, color=color)  # 保持引用，避免被回收
        self.button = ctk.CTkButton(
            self.frame,
            text=f"  {name}",
            image=self._avatar,
            compound="left",
            height=self.HEIGHT,
            corner_radius=8,
            anchor="w",
            fg_color="transparent",
            text_color=MUTED,
            hover_color=CARD_HOVER,
            font=ctk.CTkFont(size=13),
            command=command,
        )
        self.button.pack(fill="both", expand=True, padx=(8, 0))

        # 放在按钮之后创建，保证显示在按钮上层
        self._bar = ctk.CTkFrame(
            self.frame, width=3, height=18, corner_radius=2, fg_color=SIDEBAR
        )
        self._bar.place(x=1, rely=0.5, anchor="w")

    def set_selected(self, selected: bool) -> None:
        self.button.configure(
            fg_color=SELECTED if selected else "transparent",
            text_color=TEXT if selected else MUTED,
        )
        self._bar.configure(fg_color=ACCENT if selected else SIDEBAR)


class SidebarMixin:
    """左侧栏：搜索、项目列表渲染与选中样式。"""

    def _build_sidebar(self) -> None:
        try:
            cfg = load_config_json()
        except Exception:
            cfg = {}
        saved = cfg.get("collapsed_groups")
        self._collapsed_groups = {
            str(g) for g in (saved if isinstance(saved, list) else [])
            if g is not None
        }

        self.sidebar = ctk.CTkFrame(self, width=SIDEBAR_WIDTH, corner_radius=0, fg_color=SIDEBAR)
        self.sidebar.pack(side="left", fill="y")
        self.sidebar.pack_propagate(False)

        top = ctk.CTkFrame(self.sidebar, fg_color="transparent")
        top.pack(fill="x", padx=14, pady=(14, 2))
        ctk.CTkLabel(
            top, text="csman", font=ctk.CTkFont(size=20, weight="bold"), text_color=TEXT
        ).pack(side="left")
        ctk.CTkLabel(
            top, text=f"v{__version__}", font=ctk.CTkFont(size=11), text_color=MUTED
        ).pack(side="left", padx=(6, 0), pady=(5, 0))

        ctk.CTkButton(
            top, width=30, height=28, text="", image=icon("settings", MUTED, 15),
            fg_color="transparent", border_width=1, border_color=BORDER,
            hover_color=CARD_HOVER, command=self.open_settings,
        ).pack(side="right")
        ctk.CTkButton(
            top, width=30, height=28, text="", image=icon("refresh-cw", MUTED, 15),
            fg_color="transparent", border_width=1, border_color=BORDER,
            hover_color=CARD_HOVER, command=self.reload_projects,
        ).pack(side="right", padx=(0, 6))
        ctk.CTkButton(
            top, width=30, height=28, text="", image=icon("stethoscope", MUTED, 15),
            fg_color="transparent", border_width=1, border_color=BORDER,
            hover_color=CARD_HOVER, command=self.check_health,
        ).pack(side="right", padx=(0, 6))

        ctk.CTkLabel(
            self.sidebar, text="项目环境管理器", font=ctk.CTkFont(size=11),
            text_color=MUTED, anchor="w",
        ).pack(fill="x", padx=14, pady=(0, 12))

        self.search_var = ctk.StringVar()
        self.search_var.trace_add("write", self._on_search_change)
        search_row = ctk.CTkFrame(self.sidebar, fg_color="transparent")
        search_row.pack(fill="x", padx=14, pady=(0, 8))
        # 搜索框自绘：外框 + 放大镜 + 无边框输入框（CTkEntry 内部无法放图标）
        search_box = ctk.CTkFrame(
            search_row, fg_color=CARD, corner_radius=8,
            border_width=1, border_color=BORDER, height=32,
        )
        search_box.pack(side="left", fill="x", expand=True)
        search_box.pack_propagate(False)
        ctk.CTkLabel(
            search_box, text="", image=icon("search", MUTED, 14)
        ).pack(side="left", padx=(10, 4))
        # 不直接把 StringVar 交给 CTkEntry：本地版本里带 textvariable 时占位文字不会显示
        self.search_entry = ctk.CTkEntry(
            search_box, placeholder_text="搜索项目…",
            height=26, corner_radius=0, border_width=0, fg_color="transparent",
            text_color=TEXT, placeholder_text_color=MUTED,
            font=ctk.CTkFont(size=12),
        )
        self.search_entry.pack(side="left", fill="x", expand=True, padx=(0, 8))
        self.search_entry.bind("<KeyRelease>", self._sync_search)
        self.search_entry.bind(
            "<FocusIn>", lambda _e: search_box.configure(border_color=ACCENT)
        )
        self.search_entry.bind(
            "<FocusOut>", lambda _e: search_box.configure(border_color=BORDER)
        )
        ctk.CTkButton(
            search_row, text="", image=icon("plus", ACCENT, 18),
            width=32, height=32, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            hover_color=CARD_HOVER,
            command=self.open_add_project_dialog,
        ).pack(side="left", padx=(8, 0))

        self.project_list = ctk.CTkScrollableFrame(
            self.sidebar, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self.project_list.pack(fill="both", expand=True, padx=6, pady=(0, 6))

    def _sync_search(self, _event=None) -> None:
        value = self.search_entry.get()
        if value != self.search_var.get():
            self.search_var.set(value)

    def _on_search_change(self, *_args) -> None:
        if self._search_after_id is not None:
            self.after_cancel(self._search_after_id)
        self._search_after_id = self.after(150, self._run_search)

    def _run_search(self) -> None:
        self._search_after_id = None
        self._render_project_list()

    def _render_project_list(self) -> None:
        self._clear(self.project_list)
        self._project_buttons = {}
        keyword = self.search_var.get().strip().lower()
        projects = [
            p
            for p in self.projects
            if not keyword
            or keyword in p["name"].lower()
            or keyword in (p["group"] or "").lower()
            or keyword in (p["description"] or "").lower()
        ]

        if not projects:
            self._render_list_empty(bool(keyword))
            return

        # 同名分组归到一起（后端排序在未配置分组顺序时是按名字排的，直接渲染会出现重复组标题）
        grouped: dict[str, list[dict]] = {}
        for p in projects:
            grouped.setdefault(p["group"] or "", []).append(p)

        searching = bool(keyword)
        for group, items in grouped.items():
            # 搜索时强制展开，避免命中的项目被折叠藏住
            collapsed = not searching and group in self._collapsed_groups
            self._build_group_header(
                group or "未分组", len(items), collapsed, searching, group
            )
            if collapsed:
                continue
            for p in items:
                row = ProjectRow(
                    self.project_list,
                    p["name"],
                    lambda pp=p: self.select_project(pp["name"]),
                    p.get("icon") or "",
                    p.get("color") or "",
                )
                self._project_buttons[p["name"]] = row
                self._style_project_button(row, self.selected_name == p["name"])
                # 右键：先选中该项目，再弹出与详情头部一致的五个操作
                for seq in ("<Button-3>", "<Button-2>"):
                    row.button.bind(
                        seq, lambda e, pp=p: self._show_project_menu(e, pp)
                    )
                    row.frame.bind(
                        seq, lambda e, pp=p: self._show_project_menu(e, pp)
                    )

    def _show_project_menu(self, event, project: dict) -> None:
        """侧栏项目行的右键菜单（对齐详情头部五个按钮）。"""
        self.select_project(project["name"])
        x, y = event.x_root, event.y_root

        def open_add_menu() -> None:
            self._popup_menu(
                x, y,
                [
                    ("连接", self.open_add_conn_dialog, "terminal"),
                    ("数据库", self.open_add_db_dialog, "database"),
                    ("链接", self.open_add_site_dialog, "link"),
                    ("密钥", self.open_add_secret_dialog, "key"),
                    ("打开方式", self.open_add_open_dialog, "folder-open"),
                    ("隧道", self.open_add_tunnel_dialog, "route"),
                ],
            )

        self._popup_menu(
            x, y,
            [
                ("用编辑器打开", self.open_editor, "code"),
                ("打开目录", self.open_folder, "folder-open"),
                ("修改信息", self.open_edit_project_dialog, "pencil"),
                ("添加…", open_add_menu, "plus"),
                ("移出项目", self.remove_project_action, "x", "danger"),
            ],
        )

    def _build_group_header(
        self, title: str, count: int, collapsed: bool,
        searching: bool, key: str,
    ) -> None:
        """组标题：箭头 + 组名 + 数量小胶囊；点击整行折叠 / 展开。"""
        header = ctk.CTkFrame(
            self.project_list, fg_color="transparent", corner_radius=6
        )
        header.pack(fill="x", padx=10, pady=(12, 4))
        ctk.CTkLabel(
            header, text="",
            image=icon("chevron-right" if collapsed else "chevron-down", MUTED, 12),
        ).pack(side="left", padx=(4, 2))
        ctk.CTkLabel(
            header, text=title, font=ctk.CTkFont(size=11, weight="bold"),
            text_color=MUTED, anchor="w",
        ).pack(side="left")
        ctk.CTkLabel(
            header, text=str(count), width=22, height=16, corner_radius=8,
            fg_color=CARD, text_color=MUTED, font=ctk.CTkFont(size=10),
        ).pack(side="left", padx=(6, 0))
        if searching:
            return  # 搜索中不响应折叠，保持命中的项目可见

        def enter(_e=None):
            header.configure(fg_color=CARD_HOVER)

        def leave(_e=None):
            header.configure(fg_color="transparent")

        def toggle(_e=None):
            self._toggle_group(key)

        # 整行可点：标题、数量和箭头都绑同一套事件
        for w in (header, *header.winfo_children()):
            w.bind("<Button-1>", toggle)
            w.bind("<Enter>", enter)
            w.bind("<Leave>", leave)
            try:
                w.configure(cursor="hand2")
            except Exception:
                pass

    def _toggle_group(self, group: str) -> None:
        try:
            position = self.project_list._parent_canvas.yview()[0]
        except Exception:
            position = None
        key = group or ""
        if key in self._collapsed_groups:
            self._collapsed_groups.discard(key)
        else:
            self._collapsed_groups.add(key)
        self._save_collapsed_groups()
        self._render_project_list()
        if position is not None:
            # 重建列表会回到顶部，尽量停在刚才的位置
            self.after_idle(lambda: self._restore_sidebar_scroll(position))

    def _restore_sidebar_scroll(self, position: float) -> None:
        try:
            self.project_list._parent_canvas.yview_moveto(position)
        except Exception:
            pass

    def _expand_group(self, group: str) -> bool:
        """展开指定分组（程序化选中时用），返回是否发生了变化。"""
        key = group or ""
        if key not in self._collapsed_groups:
            return False
        self._collapsed_groups.discard(key)
        self._save_collapsed_groups()
        return True

    def _save_collapsed_groups(self) -> None:
        """折叠状态是纯 GUI 偏好，直接写配置，不值得为每次点击起子进程。"""
        try:
            from ..config import load_config, save_config

            cfg = load_config()
            groups = sorted(self._collapsed_groups)
            if groups:
                cfg["collapsed_groups"] = groups
            else:
                cfg.pop("collapsed_groups", None)
            save_config(cfg)
        except Exception as e:
            self._set_status(f"保存分组折叠状态失败：{e}", error=True)

    def _render_list_empty(self, searching: bool) -> None:
        """列表为空时的占位：图标 + 标题 + 操作提示。"""
        box = ctk.CTkFrame(self.project_list, fg_color="transparent")
        box.pack(fill="x", pady=(36, 0))
        ctk.CTkLabel(
            box, text="", image=icon("search" if searching else "folder", MUTED, 26)
        ).pack()
        ctk.CTkLabel(
            box, text="没有匹配的项目" if searching else "还没有项目",
            font=ctk.CTkFont(size=12, weight="bold"), text_color=MUTED,
        ).pack(pady=(8, 0))
        ctk.CTkLabel(
            box,
            text="换个关键词试试" if searching else "点右侧的加号按钮，或执行\ncsman project-add <名字> <路径>",
            font=ctk.CTkFont(size=11), text_color=MUTED, justify="center",
        ).pack(pady=(4, 0))

    @staticmethod
    def _style_project_button(row: ProjectRow, selected: bool) -> None:
        row.set_selected(selected)
