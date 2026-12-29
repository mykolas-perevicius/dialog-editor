"""Keep generated logs and machine-specific paths out of the checkout."""
import re
import subprocess
from pathlib import Path

logs = ["logs/latest-build.log", "done.log", "dx-serve.log"]
tracked = subprocess.check_output(["git", "ls-files", *logs], text=True)
assert not tracked, tracked
for log in logs:
    subprocess.run(["git", "check-ignore", "-q", log], check=True)
for path in ["README.md", "docs/codex-hand-off.md"]:
    assert not re.search(r"/(?:Users|home)/|[a-zA-Z]:\\Users\\|latest-build\.log", Path(path).read_text()), path
