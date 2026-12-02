#!/usr/bin/env python3
"""`launcher.py [--remove]` — rusty in the desktop's app search (#1315).

`make launcher` builds the dev editor and runs this, so "Rusty" opens from the
Linux app grid and search like any installed app.

What it installs, in the user's home and nowhere else: `rusty.desktop` in
`$XDG_DATA_HOME/applications` (default `~/.local/share`), and the logo from
`engine/icon/` in the user's `hicolor` icon theme. The editor's window names itself
`rusty` (`shell::editor::start`'s `APP_ID`, held equal to ours by a test), which is
how the desktop matches the open window to this entry and gives it the logo:
Wayland takes a window's icon from its `.desktop` file only. The theme's icon cache
is refreshed only when one exists, as `xdg-icon-resource` does: a cache made here
would go stale when another app adds an icon, hiding it.

The entry starts `<checkout>/target/debug/rusty`, the binary itself, so every later
`cargo build --features dev --bin rusty` is what it opens. The binary finds the
engine's files from its own location (`core::project::locate::engine_dir`), so
the working directory does not matter. A linked worktree is refused: it is
removed when its branch merges, and the entry would start nothing.
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

CHECKOUT = Path(__file__).resolve().parents[2]
ICONS = CHECKOUT / "engine" / "icon"
# The app id `shell::boot::editor_app_id` gives the window, and so the entry's name.
APP_ID = "rusty"
LINUX_ICON_SIDES = (16, 32, 256, 512, 1024)


def binary(root: Path) -> Path:
    return root / "target" / "debug" / "rusty"


def _desktop_string(value: str) -> str:
    """A `.desktop` string value: backslash and control characters escaped."""
    return value.replace("\\", "\\\\").replace("\n", "\\n").replace("\t", "\\t")


def _exec_arg(value: str) -> str:
    """One `Exec` argument, double-quoted with the spec's escapes (`%` doubled, as a
    field code would read it), then escaped as a string."""
    quoted = "".join("\\" + c if c in '"`$\\' else c for c in value).replace("%", "%%")
    return _desktop_string(f'"{quoted}"')


def desktop_entry(root: Path) -> str:
    """The `rusty.desktop` that starts the editor from `root`."""
    return "\n".join(
        [
            "[Desktop Entry]",
            "Type=Application",
            "Name=Rusty",
            "GenericName=Game Engine",
            f"Comment={_desktop_string(f'The rusty editor, from {root}')}",
            f"Exec={_exec_arg(str(binary(root)))}",
            f"Icon={APP_ID}",
            "Terminal=false",
            "Categories=Development;",
            "Keywords=game;engine;editor;",
            f"StartupWMClass={APP_ID}",
            "",
        ]
    )


def linux_paths(env: dict[str, str], home: Path) -> tuple[Path, Path]:
    """`(the .desktop file, the hicolor theme folder)` under the user's data home."""
    data = Path(env.get("XDG_DATA_HOME") or home / ".local" / "share")
    return data / "applications" / f"{APP_ID}.desktop", data / "icons" / "hicolor"


def linked_worktree(root: Path) -> bool:
    """True in a linked worktree, whose `.git` is a file naming the main one."""
    return (root / ".git").is_file()


def _refresh_icons(theme: Path) -> None:
    """Tell the desktop the theme changed: bump its folder's mtime, and rebuild
    the cache only when one exists (`xdg-icon-resource`'s rule)."""
    if theme.is_dir():
        os.utime(theme)
    if (theme / "icon-theme.cache").exists():
        _quietly("gtk-update-icon-cache", "--quiet", "--ignore-theme-index", str(theme))


def _quietly(*argv: str) -> None:
    """Run a desktop's optional refresh tool; its absence is not an error."""
    if shutil.which(argv[0]):
        subprocess.run(argv, check=False, capture_output=True)


def install_linux(root: Path, entry: Path, theme: Path) -> None:
    for side in LINUX_ICON_SIDES:
        icon = theme / f"{side}x{side}" / "apps" / f"{APP_ID}.png"
        icon.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ICONS / f"rusty-{side}.png", icon)
    entry.parent.mkdir(parents=True, exist_ok=True)
    entry.write_text(desktop_entry(root), encoding="utf-8")
    _quietly("update-desktop-database", str(entry.parent))
    _refresh_icons(theme)


def remove_linux(entry: Path, theme: Path) -> None:
    entry.unlink(missing_ok=True)
    for side in LINUX_ICON_SIDES:
        (theme / f"{side}x{side}" / "apps" / f"{APP_ID}.png").unlink(missing_ok=True)
    _quietly("update-desktop-database", str(entry.parent))
    _refresh_icons(theme)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--remove", action="store_true", help="take the entry away")
    args = parser.parse_args(argv)
    if not args.remove and linked_worktree(CHECKOUT):
        print(
            f"launcher: {CHECKOUT} is a linked worktree, removed when its branch merges;"
            " run `make launcher` in the main checkout",
            file=sys.stderr,
        )
        return 1
    if not sys.platform.startswith("linux"):
        print(f"launcher: {sys.platform} is not supported (Linux is)", file=sys.stderr)
        return 1
    entry, theme = linux_paths(dict(os.environ), Path.home())
    if args.remove:
        remove_linux(entry, theme)
        print(f"launcher: removed {entry}")
    else:
        install_linux(CHECKOUT, entry, theme)
        if not binary(CHECKOUT).exists():
            print(f"launcher: {binary(CHECKOUT)} is not built yet", file=sys.stderr)
        print(f"launcher: installed {entry}, starting {binary(CHECKOUT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
