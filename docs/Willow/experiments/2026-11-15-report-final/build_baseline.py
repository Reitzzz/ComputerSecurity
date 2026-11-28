"""Build the original production sources with the current experiment harness.

Run in the existing VM with the overlay tar prepared from Git and the recorded
current-source manifest. The original workspace bytes are restored on exit.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("overlay", type=Path)
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    root = Path("/mnt/willow-build")
    workspace = root / "baseline"
    with tarfile.open(args.overlay) as archive:
        replacements = {member.name: archive.extractfile(member).read() for member in archive}
    originals = {(workspace / name): (workspace / name).read_bytes() for name in replacements}
    try:
        for name, content in replacements.items():
            (workspace / name).write_bytes(content)
        command = [
            str(root / "bin/bazel"), "--output_user_root=" + str(root / "bazel"),
            "--host_jvm_args=-Xmx1024m", "build", "-c", "opt", "--jobs=2",
            "--local_resources=memory=2048", "--repository_cache=" + str(root / "repository-cache"),
            "--distdir=" + str(root / "downloads"), "--define=willow_baseline=upstream",
            "//willow/benches:run_shell_benchmark",
        ]
        with (args.evidence / "upstream-build.log").open("x", encoding="utf-8") as log:
            log.write(json.dumps(command) + "\n")
            log.flush()
            subprocess.run(
                command, cwd=workspace,
                env=dict(os.environ, CARGO_HOME=str(root / "cargo"), RUSTUP_HOME=str(root / "rustup")),
                stdout=log, stderr=subprocess.STDOUT, check=True,
            )
        binary = root / "bin/report-upstream-experiment"
        shutil.copy2(workspace / "bazel-bin/willow/benches/run_shell_benchmark", binary)
        manifest = json.loads((args.evidence / "host-source-sha256.json").read_text(encoding="utf-8"))
        identity = {
            "binary": str(binary), "sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
            "production_base": "3ebc3efe1a381bdf1dabd98e44682645215c6193",
            "linkage_fix": "287e21e761e503078af35a255144a28f15ff0527",
            "harness_source_head": manifest["head"],
            "source_sha256": {
                name: hashlib.sha256((workspace / name).read_bytes().replace(b"\r\n", b"\n")).hexdigest()
                for name in manifest["source_sha256"]
            },
        }
        (args.evidence / "upstream-identity.json").write_text(json.dumps(identity, indent=2) + "\n", encoding="utf-8")
        print(json.dumps({key: value for key, value in identity.items() if key != "source_sha256"}), flush=True)
    finally:
        for path, content in originals.items():
            path.write_bytes(content)
    assert all(path.read_bytes() == content for path, content in originals.items())


if __name__ == "__main__":
    main()
