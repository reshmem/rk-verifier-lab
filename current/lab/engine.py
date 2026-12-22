"""Install the verifier into the pinned Kaspa measurement workspace."""
import os
from pathlib import Path
import shutil
from subprocess import run

LAB = Path(__file__).resolve().parent
HOST = Path("crypto/txscript/src")
PATCH = LAB / "host.patch"


def install_hooks():
    # Check the whole patch before writing. A partly upgraded host must fail.
    # A surrounding Git repository can otherwise silently skip every hunk.
    env = dict(os.environ, GIT_CEILING_DIRECTORIES=str(Path.cwd().parent))

    def applicable(*flags):
        check = run(["git", "apply", "--check", *flags, PATCH], env=env, capture_output=True)
        return check.returncode == 0

    clean = applicable()
    installed = applicable("--reverse")
    if clean and not installed:
        run(["git", "apply", PATCH], env=env, check=True)
    elif clean == installed:
        raise SystemExit("Verifier hooks do not match the pinned host. Run scripts/benchmark.sh in a fresh workspace.")


def install_sources():
    source = LAB / "src"
    for path in (source / "verifier").rglob("*.rs"):
        target = HOST / path.relative_to(source)
        target.parent.mkdir(parents=True, exist_ok=True)
        if not target.exists() or target.read_bytes() != path.read_bytes():
            shutil.copyfile(path, target)
    templates = HOST / "templates.rs"
    compiler = source / "compiler.rs"
    if not templates.exists() or templates.read_bytes() != compiler.read_bytes():
        shutil.copyfile(compiler, templates)


if __name__ == "__main__":
    install_hooks()
    install_sources()
