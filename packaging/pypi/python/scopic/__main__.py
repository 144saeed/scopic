"""`python -m scopic`: run the `scopic` executable installed by this wheel (§16.3)."""

import os
import sys
import sysconfig


def _binary() -> str:
    exe = "scopic.exe" if os.name == "nt" else "scopic"
    candidates = [sysconfig.get_path("scripts")]
    user = sysconfig.get_path("scripts", f"{os.name}_user")
    if user:
        candidates.append(user)
    for directory in candidates:
        path = os.path.join(directory, exe)
        if os.path.isfile(path):
            return path
    sys.exit(f"scopic: the {exe} executable is not installed next to this Python")


def main() -> None:
    binary = _binary()
    argv = [binary, *sys.argv[1:]]
    if os.name == "nt":
        import subprocess

        sys.exit(subprocess.call(argv))
    os.execv(binary, argv)


if __name__ == "__main__":
    main()
