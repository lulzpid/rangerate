import json
import os
import subprocess
import tempfile
from pathlib import Path

with tempfile.TemporaryDirectory() as tmp:
    stub = Path(tmp) / "rtl_sdr"
    stub.write_text("""#!/bin/sh
set -eu
test "$1" = "-f" && test "$2" = 436950000 || exit 2
test "$3" = "-s" && test "$4" = 240000 || exit 3
test "$5" = "-n" && test "$6" = 240000 || exit 4
dd if=/dev/zero of="$7" bs=240000 count="$BLOCKS" 2>/dev/null
""")
    stub.chmod(0o700)
    for blocks in (1, 2):
        dest = Path(tmp) / str(blocks)
        args = ["target/release/rangerate", "--station", "station.example.json",
                "record", str(dest), "--center", "436950000", "--seconds", "1"]
        result = subprocess.run(args, env=dict(os.environ, PATH=tmp + os.pathsep + os.environ["PATH"],
                                               BLOCKS=str(blocks)), capture_output=True)
        folder, = dest.iterdir()
        meta = folder / "iq.sigmf-meta"
        if blocks == 1:
            assert result.returncode and b"Incomplete RTL-SDR capture" in result.stderr
            assert not meta.exists()
        else:
            assert result.returncode == 0, result.stderr
            assert json.loads(meta.read_text())["captures"][0]["core:frequency"] == 436950000
            rows = json.loads((folder / "iq.json").read_text())["rows"]
            assert len(rows) == 3 and all(row["measured_hz"] is None for row in rows)
print("Receiver stub checks passed")
