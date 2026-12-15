"""Exercise the exported binary on its target OS, including release builds."""
from pathlib import Path
import subprocess
import sys
import tempfile

binary = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as tmp:
    log = Path(tmp) / "desktop.log"
    result = subprocess.run([binary, "--headless", "--log-file", log, "--", "--smoke"], timeout=60)
    text = log.read_text(encoding="utf-8") if log.is_file() else ""
print(text)
result.check_returncode()
if "ERROR:" in text or "Desktop smoke passed" not in text:
    raise SystemExit("Incomplete or invalid desktop replay")
