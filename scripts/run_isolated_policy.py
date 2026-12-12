#!/usr/bin/env python3
"""Trusted launcher, for a disposable Linux CI worker only. No host mounts."""
import os
import pathlib
import sys

IMAGE = "docker.io/library/python@sha256:4a68d3169325c47e1bafbb86425220f03fbdff6f079a419e8d39407183288217"

if len(sys.argv) != 2:
    raise SystemExit("expected candidate source path")
source = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
if len(source.encode()) > 65536:
    raise SystemExit("oversized candidate source")
os.execvp("docker", ["docker", "run", "--rm", "-i", "--pull=never",
    "--network=none", "--read-only", "--user=65534:65534",
    "--cap-drop=ALL", "--security-opt=no-new-privileges",
    "--pids-limit=32", "--memory=128m", "--cpus=1",
    "--tmpfs=/tmp:rw,noexec,nosuid,nodev,size=8m", "--workdir=/tmp",
    IMAGE, "python", "-I", "-u", "-c", source])
