import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

BUNDLES_PATH = Path("devutils/configs/bundles.json")
REPORTS_DIR = Path("devutils/reports")
NOTES_PATH = Path("devutils/configs/notes.md")
JUST_DIR = Path("devutils/just")
PROJECT_JUST_PATH = JUST_DIR / "project.just"

BASE_REPOMIX_CONFIG = {
    "output": {
        "style": "xml",
        "fileSummary": True,
        "directoryStructure": True,
        "removeComments": False,
        "removeEmptyLines": False,
        "showLineNumbers": False,
        "topFilesLength": 10,
        "copyToClipboard": False,
    },
    "ignore": {
        "useGitignore": True,
        "useDefaultPatterns": True,
        "customPatterns": [
            "devutils/reports/**",
            "**/.venv/**",
            "**/__pycache__/**",
            "*.tmp",
            "uv.lock",
            "Cargo.lock",
            "**/target/**",
            "package-lock.json",
            "pnpm-lock.yaml",
            "poetry.lock",
            # Never bundle credentials, even by accident.
            "**/.env",
            "**/.env.*",
            "**/*.pem",
            "**/*.key",
            "**/.npmrc",
            "**/.pypirc",
            "**/credentials*",
        ],
    },
}

SYSTEM_PROFILES = {
    "devutils": {
        "include": ["justfile", "devutils/**"],
        "ignore": ["devutils/reports/**"],
    },
    "devconfigs": {
        "include": ["devutils/configs/**"],
        "ignore": [],
    },
}


def load_bundles() -> dict:
    if not BUNDLES_PATH.exists():
        return {"trees": {}, "repomix": {}}
    return json.loads(BUNDLES_PATH.read_text(encoding="utf-8"))


def show_info() -> None:
    data = load_bundles()
    trees = list(data.get("trees", {}).keys())
    mixes = list(data.get("repomix", {}).keys())
    print("=== Configured Profiles ===")
    print("Trees:          ", ", ".join(trees) if trees else "(none)")
    print("Project Bundles:", ", ".join(mixes) if mixes else "(none)")
    print("System Bundles:  devutils, devconfigs")


def show_status() -> None:
    files = (
        sorted(
            p
            for p in REPORTS_DIR.iterdir()
            if p.is_file() and p.suffix in {".txt", ".md", ".xml"}
        )
        if REPORTS_DIR.exists()
        else []
    )
    if not files:
        print("Reports directory is empty.")
        return

    print("\n=== Generated Reports Summary ===")
    print(f"{'File':<32} | {'Size (KB)':>10} | {'Est. Tokens':>12}")
    print("-" * 60)
    total_tokens = 0
    for f in files:
        content = f.read_text(encoding="utf-8", errors="ignore")
        size_kb = f.stat().st_size / 1024
        est_tokens = len(content) // 4
        total_tokens += est_tokens
        print(f"{f.name:<32} | {size_kb:>10.1f} | {est_tokens:>12,}")
    print("-" * 60)
    print(f"{'TOTAL':<32} | {'':>10} | {total_tokens:>12,}\n")


_SIZE_UNITS = {
    "b": 1,
    "kb": 1024,
    "k": 1024,
    "mb": 1024**2,
    "m": 1024**2,
    "gb": 1024**3,
    "g": 1024**3,
}


def _parse_byte_size(value: float | str) -> int:
    if isinstance(value, bool):
        raise TypeError(f"Invalid size value: {value}")
    if isinstance(value, (int, float)):
        size = int(value)
        if size <= 0:
            raise ValueError(f"Size must be positive: {value}")
        return size
    if isinstance(value, str):
        match = re.fullmatch(r"\s*(\d+(?:\.\d+)?)\s*([a-zA-Z]*)\s*", value)
        if match:
            num = float(match.group(1))
            unit = match.group(2).lower() or "b"
            if unit in _SIZE_UNITS and num > 0:
                return int(num * _SIZE_UNITS[unit])
    raise ValueError(f"Invalid byte size specification: {value!r}")


def _find_bundle_outputs(out_file: Path) -> list[Path]:
    if out_file.exists() and out_file.is_file():
        return [out_file]

    parent = out_file.parent
    if not parent.exists():
        return []

    stem = out_file.stem
    suffix = out_file.suffix
    pattern = re.compile(rf"^{re.escape(stem)}\.(\d+){re.escape(suffix)}$")
    parts: list[tuple[int, Path]] = []
    for candidate in parent.iterdir():
        if candidate.is_file():
            m = pattern.match(candidate.name)
            if m:
                parts.append((int(m.group(1)), candidate))

    parts.sort(key=lambda item: item[0])
    return [p for _, p in parts]


def _write_clipboard_text(text: str) -> None:
    if os.environ.get("WAYLAND_DISPLAY") and shutil.which("wl-copy"):
        subprocess.run(["wl-copy"], input=text, text=True, check=True)
    elif shutil.which("xclip"):
        subprocess.run(
            ["xclip", "-selection", "clipboard"], input=text, text=True, check=True
        )
    elif shutil.which("wl-copy"):
        subprocess.run(["wl-copy"], input=text, text=True, check=True)
    else:
        print("Error: No clipboard tool found (install wl-copy or xclip).")
        sys.exit(1)


def _select_parts_fzf(available: list[str]) -> list[str]:
    if not shutil.which("fzf") or not available:
        return []
    res = subprocess.run(
        [
            "fzf",
            "--multi",
            "--prompt",
            "Select part(s) (TAB to mark, ENTER to confirm) > ",
            "--layout=reverse",
            "--border=rounded",
        ],
        input="\n".join(available),
        text=True,
        capture_output=True,
        check=False,
    )
    if res.returncode != 0 or not res.stdout.strip():
        return []
    return [line.strip() for line in res.stdout.splitlines() if line.strip()]


def _resolve_part_selector(target: str) -> list[Path]:
    match = re.fullmatch(r"([a-zA-Z0-9_-]+)\.(\*|\d+(?:[-,]\d+)*)", target)
    if not match:
        return []

    bundle_name, spec = match.group(1), match.group(2)
    split_parts = _find_bundle_outputs(REPORTS_DIR / f"repomix-{bundle_name}.txt")
    if not split_parts:
        return []

    if spec == "*":
        return split_parts

    by_num: dict[int, Path] = {}
    for p in split_parts:
        m = re.search(r"\.(\d+)\.[^.]+$", p.name)
        if m:
            by_num[int(m.group(1))] = p

    selected: list[Path] = []
    for token in spec.split(","):
        if "-" in token:
            start_s, end_s = token.split("-", 1)
            start, end = int(start_s), int(end_s)
            for idx in range(start, end + 1):
                if idx in by_num and by_num[idx] not in selected:
                    selected.append(by_num[idx])
        else:
            idx = int(token)
            if idx in by_num and by_num[idx] not in selected:
                selected.append(by_num[idx])
    return selected


def copy_to_clipboard(target: str) -> None:
    candidates = [
        REPORTS_DIR / target,
        REPORTS_DIR / f"{target}.txt",
        REPORTS_DIR / f"repomix-{target}.txt",
        REPORTS_DIR / f"tree-{target}.txt",
    ]
    found_single = next((p for p in candidates if p.exists() and p.is_file()), None)
    files_to_copy: list[Path] = [found_single] if found_single else []

    if not files_to_copy:
        files_to_copy = _resolve_part_selector(target)

    if not files_to_copy:
        split_parts = _find_bundle_outputs(REPORTS_DIR / f"repomix-{target}.txt")
        if len(split_parts) == 1:
            files_to_copy = [split_parts[0]]
        elif len(split_parts) > 1:
            selected_names = _select_parts_fzf([p.name for p in split_parts])
            if selected_names:
                files_to_copy = [REPORTS_DIR / name for name in selected_names]
            else:
                files_to_copy = [split_parts[0]]
                print(
                    f"[INFO] Multiple split parts found ({len(split_parts)} files); "
                    f"defaulting to {split_parts[0].name}."
                )

    if not files_to_copy:
        print(f"Error: Could not find report matching '{target}' in {REPORTS_DIR}/")
        sys.exit(1)

    if len(files_to_copy) == 1:
        text = files_to_copy[0].read_text(encoding="utf-8")
        _write_clipboard_text(text)
        print(
            f"[OK] Copied {files_to_copy[0].name} ({len(text) // 4:,} est. tokens) to clipboard."
        )
    else:
        combined = "\n\n".join(
            p.read_text(encoding="utf-8").strip() for p in files_to_copy
        )
        _write_clipboard_text(combined)
        names = ", ".join(p.name for p in files_to_copy)
        print(
            f"[OK] Copied {len(files_to_copy)} parts ({names} — ~{len(combined) // 4:,} est. tokens) to clipboard."
        )


def sync_just_modules() -> None:
    extra_files = sorted(
        p.name
        for p in JUST_DIR.glob("*.just")
        if p.name not in {"dev.just", "project.just"}
    )
    existing = (
        PROJECT_JUST_PATH.read_text(encoding="utf-8")
        if PROJECT_JUST_PATH.exists()
        else ""
    )
    lines = [
        line
        for line in existing.splitlines()
        if not line.strip().startswith("import '")
        and not line.strip().startswith("import? '")
    ]
    imports = [f"import '{name}'" for name in extra_files]
    new_content = "\n".join(imports + ([""] if imports else []) + lines).strip() + "\n"
    PROJECT_JUST_PATH.write_text(new_content, encoding="utf-8")
    print(
        f"[OK] Synced {len(extra_files)} extra just file(s) into {PROJECT_JUST_PATH}."
    )


def _deep_merge(base: dict, override: dict) -> dict:
    for key, val in override.items():
        if isinstance(val, dict) and isinstance(base.get(key), dict):
            _deep_merge(base[key], val)
        else:
            base[key] = val
    return base


def run_bundle(name: str, profile_cfg: dict, is_system: bool = False) -> None:
    merged = json.loads(json.dumps(BASE_REPOMIX_CONFIG))
    merged["output"]["filePath"] = str(REPORTS_DIR / f"repomix-{name}.txt")

    if not is_system:
        merged["ignore"]["customPatterns"].extend(["devutils/**", "justfile"])

    override_cfg = dict(profile_cfg)
    user_ignore = override_cfg.pop("ignore", None)
    _deep_merge(merged, override_cfg)

    if isinstance(user_ignore, list):
        merged["ignore"]["customPatterns"].extend(user_ignore)
    elif isinstance(user_ignore, dict):
        user_ignore = dict(user_ignore)
        extra = user_ignore.pop("customPatterns", [])
        _deep_merge(merged["ignore"], user_ignore)
        merged["ignore"]["customPatterns"].extend(extra)

    if "splitOutput" in merged["output"]:
        try:
            merged["output"]["splitOutput"] = _parse_byte_size(
                merged["output"]["splitOutput"]
            )
        except (ValueError, TypeError) as exc:
            print(f"[ERROR] Invalid splitOutput in profile '{name}': {exc}")
            sys.exit(1)

    raw_out = Path(merged["output"]["filePath"])
    out_file = REPORTS_DIR / raw_out if len(raw_out.parts) == 1 else raw_out
    merged["output"]["filePath"] = str(out_file)

    repomix_bin = shutil.which("repomix")
    cmd_prefix = [repomix_bin] if repomix_bin else ["npx", "--yes", "repomix@latest"]

    with tempfile.NamedTemporaryFile(
        mode="w", suffix=".json", delete=True, encoding="utf-8"
    ) as tmp:
        json.dump(merged, tmp, indent=2)
        tmp.flush()
        print(f"[RUN] Bundling '{name}' -> {out_file}")
        try:
            subprocess.run(cmd_prefix + ["-c", tmp.name], check=True)
        except subprocess.CalledProcessError as exc:
            print(f"[ERROR] repomix failed for '{name}' (exit code {exc.returncode}).")
            sys.exit(exc.returncode)

    if not is_system and NOTES_PATH.exists():
        notes_text = NOTES_PATH.read_text(encoding="utf-8").strip()
        output_files = _find_bundle_outputs(out_file)
        if notes_text and output_files:
            first_file = output_files[0]
            original = first_file.read_text(encoding="utf-8")
            first_file.write_text(
                f"<project_notes>\n{notes_text}\n</project_notes>\n\n{original}",
                encoding="utf-8",
            )


def is_devutils_enabled(data: dict) -> bool:
    return bool(data.get("bundle_devutils", False))


def build_devutils_bundle(data: dict | None = None, force: bool = False) -> bool:
    cfg_data = data if data is not None else load_bundles()
    if not force and not is_devutils_enabled(cfg_data):
        return False

    run_bundle("devutils", SYSTEM_PROFILES["devutils"], is_system=True)
    return True


def run_env_check() -> None:
    REPORTS_DIR.mkdir(parents=True, exist_ok=True)
    venvs = sorted(p for p in Path(".").rglob(".venv") if p.is_dir())
    out = REPORTS_DIR / "env-status.txt"
    lines: list[str] = []
    uv_bin = shutil.which("uv")
    for v in venvs:
        py_bin = v / "bin" / "python"
        if not py_bin.exists():
            continue
        cmd = (
            [uv_bin, "pip", "list", "--python", str(py_bin)]
            if uv_bin
            else [str(v / "bin" / "pip"), "list"]
        )
        res = subprocess.run(cmd, capture_output=True, text=True, check=False)
        lines.extend([f"=== {v} ===", res.stdout.strip(), ""])
    out.write_text(
        "\n".join(lines) if lines else "No .venv directories found.\n",
        encoding="utf-8",
    )
    print(f"[OK] Scanned {len(venvs)} .venv(s) -> {out}")


def toggle_devutils(state: str) -> None:
    enabled = state.lower() == "on"
    data = load_bundles()
    data["bundle_devutils"] = enabled
    BUNDLES_PATH.parent.mkdir(parents=True, exist_ok=True)
    BUNDLES_PATH.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    print(f"[OK] bundle_devutils -> {enabled}")


def _select_bundle_fzf(available: list[str]) -> str | None:
    if not shutil.which("fzf") or not available:
        return None
    res = subprocess.run(
        ["fzf", "--prompt", "Select bundle > ", "--layout=reverse", "--border=rounded"],
        input="\n".join(available),
        text=True,
        capture_output=True,
        check=False,
    )
    if res.returncode != 0 or not res.stdout.strip():
        return None
    return res.stdout.strip()


def main() -> None:
    REPORTS_DIR.mkdir(parents=True, exist_ok=True)
    if len(sys.argv) <= 1 or not sys.argv[1]:
        data = load_bundles()
        available = list(data.get("repomix", {}).keys()) + list(SYSTEM_PROFILES.keys())
        selected = _select_bundle_fzf(available)
        if not selected:
            print(f"Usage: just mix <target> (Available: {', '.join(available)})")
            return
        arg = selected
    else:
        arg = sys.argv[1]

    if arg == "--info":
        show_info()
        return
    if arg == "--status":
        show_status()
        return
    if arg == "--sync":
        sync_just_modules()
        return
    if arg == "--env-check":
        run_env_check()
        return
    if arg == "--toggle-devutils":
        if len(sys.argv) < 3 or sys.argv[2] not in {"on", "off"}:
            print("Usage: run_mix.py --toggle-devutils <on|off>")
            sys.exit(1)
        toggle_devutils(sys.argv[2])
        return
    if arg == "--clip":
        if len(sys.argv) < 3:
            print("Usage: run_mix.py --clip <target>")
            sys.exit(1)
        copy_to_clipboard(sys.argv[2])
        return

    data = load_bundles()
    project_mixes = data.get("repomix", {})

    if arg == "--devutils":
        force = "--force" in sys.argv[2:]
        build_devutils_bundle(data=data, force=force)
        return
    if arg == "all":
        build_devutils_bundle(data=data, force=False)
        for name, cfg in project_mixes.items():
            run_bundle(name, cfg, is_system=False)
    elif arg in SYSTEM_PROFILES:
        run_bundle(arg, SYSTEM_PROFILES[arg], is_system=True)
    elif arg in project_mixes:
        run_bundle(arg, project_mixes[arg], is_system=False)
    else:
        available = list(project_mixes.keys()) + list(SYSTEM_PROFILES.keys())
        print(f"Unknown bundle '{arg}'. Available: {', '.join(available)}")
        sys.exit(1)


if __name__ == "__main__":
    main()
