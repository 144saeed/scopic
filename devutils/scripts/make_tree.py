import fnmatch
import json
import sys
from pathlib import Path

BUNDLES_PATH = Path("devutils/configs/bundles.json")
REPORTS_DIR = Path("devutils/reports")


def is_ignored(name: str, rel_path: str, ignore_patterns: list[str]) -> bool:
    for pat in ignore_patterns:
        if pat.startswith("/"):
            if fnmatch.fnmatch(rel_path, pat[1:]):
                return True
            continue
        if "/" in pat:
            if fnmatch.fnmatch(rel_path, pat):
                return True
        elif fnmatch.fnmatch(name, pat) or fnmatch.fnmatch(rel_path, pat):
            return True
    return False


def build_tree(
    current_dir: Path,
    root_dir: Path,
    prefix: str,
    depth: int,
    max_depth: int,
    ignore_patterns: list[str],
    collapse_dirs: list[str],
) -> list[str]:
    if depth > max_depth:
        return []

    try:
        entries = sorted(
            current_dir.iterdir(),
            key=lambda p: (not p.is_dir(), p.name.lower()),
        )
    except PermissionError:
        return [f"{prefix}[Permission Denied]"]

    filtered: list[tuple[Path, str]] = []
    for e in entries:
        rel_path = e.relative_to(root_dir).as_posix()
        if not is_ignored(e.name, rel_path, ignore_patterns):
            filtered.append((e, rel_path))

    lines = []
    for idx, (entry, rel_path) in enumerate(filtered):
        is_last = idx == len(filtered) - 1
        connector = "└── " if is_last else "├── "
        extension = "    " if is_last else "│   "

        if entry.is_dir():
            if entry.name in collapse_dirs or rel_path in collapse_dirs:
                try:
                    file_count = sum(1 for _ in entry.rglob("*") if _.is_file())
                except OSError:
                    file_count = 0
                lines.append(
                    f"{prefix}{connector}{entry.name}/ [{file_count} files collapsed]"
                )
            else:
                lines.append(f"{prefix}{connector}{entry.name}/")
                lines.extend(
                    build_tree(
                        entry,
                        root_dir,
                        prefix + extension,
                        depth + 1,
                        max_depth,
                        ignore_patterns,
                        collapse_dirs,
                    )
                )
        else:
            lines.append(f"{prefix}{connector}{entry.name}")

    return lines


def generate_profile(name: str, cfg: dict) -> None:
    root = Path(cfg.get("root", ".")).resolve()
    if not root.exists():
        print(f"[SKIP] Tree '{name}': root path '{root}' does not exist.")
        return

    max_depth = cfg.get("max_depth", 5)
    ignore_patterns = cfg.get("ignore", [])
    collapse_dirs = cfg.get("collapse_dirs", [])

    header = f"{root.name}/"
    tree_lines = [header] + build_tree(
        root, root, "", 1, max_depth, ignore_patterns, collapse_dirs
    )

    REPORTS_DIR.mkdir(parents=True, exist_ok=True)
    out_file = REPORTS_DIR / f"tree-{name}.txt"
    out_file.write_text("\n".join(tree_lines) + "\n", encoding="utf-8")
    print(f"[OK] Generated {out_file}")


def main() -> None:
    REPORTS_DIR.mkdir(parents=True, exist_ok=True)
    if not BUNDLES_PATH.exists():
        print(f"Error: {BUNDLES_PATH} not found.")
        sys.exit(1)

    data = json.loads(BUNDLES_PATH.read_text(encoding="utf-8"))
    profiles = data.get("trees", {})
    target = sys.argv[1] if len(sys.argv) > 1 else "all"

    if target == "all":
        for name, cfg in profiles.items():
            generate_profile(name, cfg)
    elif target in profiles:
        generate_profile(target, profiles[target])
    else:
        print(
            f"Unknown tree profile '{target}'. Available: {', '.join(profiles.keys())}"
        )
        sys.exit(1)


if __name__ == "__main__":
    main()
