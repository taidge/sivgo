"""Print cache paths for the current Cargo workspace to GitHub Actions."""

import json
import os
from pathlib import Path
import subprocess

metadata = json.loads(
    subprocess.check_output(["cargo", "metadata", "--no-deps", "--format-version", "1"])
)
cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
print(f"target={metadata['target_directory']}")
print(f"home={cargo_home.resolve()}")
