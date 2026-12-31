"""Run from the repository root with Python 3.11+ and Cargo installed."""
from pathlib import Path
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET


def run(*args, capture=False):
    return subprocess.run(args, check=True, stdout=subprocess.PIPE if capture else None).stdout


def main():
    cargo = ["cargo", "run", "--offline", "--quiet", "--manifest-path", "rust/Cargo.toml", "--"]
    python = [sys.executable, "python/emoji_qr.py"]
    run(sys.executable, "-m", "unittest", "discover", "-s", "python")
    if not shutil.which("cargo"):
        sys.exit("Cargo is missing from PATH. Rust tests and comparisons require a local Rust toolchain.")
    run("cargo", "test", "--offline", "--manifest-path", "rust/Cargo.toml")
    Path("samples").mkdir(exist_ok=True)
    outputs = []
    for name, cmd in (("python", python), ("rust", cargo)):
        path = Path("samples", name + ".svg")
        run(*cmd, "--text", "سلام | https://example.org", "--palette", "night", "--out", path)
        ET.parse(path)
        outputs.append(path.read_bytes())
    if outputs[0] != outputs[1]:
        raise RuntimeError("SVG samples differ")
    sys.path.insert(0, str(Path("python").resolve()))
    from test_emoji_qr import CAPACITIES
    for size in CAPACITIES:
        args = ["--text", "x" * size, "--mode", "text"]
        if run(*python, *args, capture=True).splitlines() != run(*cargo, *args, capture=True).splitlines():
            raise RuntimeError(f"Text grids differ for {size} bytes")
    print("Both SVGs match, and text grids match for all 40 versions.")


if __name__ == "__main__":
    try:
        main()
    except FileNotFoundError as error:
        sys.exit(f"Missing executable or file: {error.filename or error}")
