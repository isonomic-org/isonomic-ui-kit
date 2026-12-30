# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Record the full rendering target and require both pointer feedback verdicts."""

import os
from pathlib import Path
import signal
import subprocess
import sys
import time


TERMINAL = r"""
set -eu
sleep 1
command=(cargo test --locked -p isonomic-ui --features test-support --test rendering)
echo "$ ${command[*]}"
set +e
"${command[@]}" 2>&1 | tee out/rendering.log
result=("${PIPESTATUS[@]}")
set -e
echo "Cargo exit: ${result[0]}"
echo "${result[0]}" > out/exit.txt
echo "${result[1]}" > out/tee-exit.txt
sleep 3
"""


def stop(process):
    if process.poll() is None:
        try:
            os.killpg(process.pid, signal.SIGTERM)
        except ProcessLookupError:
            process.wait()
            return
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait()


def record():
    display = os.environ["DISPLAY"]
    out = Path("out")
    out.mkdir()
    (out / "revision.txt").write_text(os.environ["GITHUB_SHA"] + "\n")
    video = out / "rendering.mp4"
    progress = Path(os.environ["RUNNER_TEMP"]) / "rendering-progress.txt"
    recorder = subprocess.Popen([
        "ffmpeg", "-hide_banner", "-loglevel", "error", "-nostats", "-stdin",
        "-progress", str(progress), "-f", "x11grab", "-framerate", "10",
        "-video_size", "1280x800", "-i", display, "-an",
        "-c:v", "libx264", "-preset", "veryfast", "-threads", "2", "-pix_fmt", "yuv420p",
        "-crf", "27", "-maxrate", "700k", "-bufsize", "1400k", "-g", "30",
        "-movflags", "+frag_keyframe+empty_moov+default_base_moof", "-n", str(video),
    ], stdin=subprocess.PIPE, start_new_session=True)
    try:
        deadline = time.monotonic() + 20
        while recorder.poll() is None:
            if progress.exists() and any(
                line.startswith("frame=") and line[6:].isdigit() and int(line[6:]) > 0
                for line in progress.read_text().splitlines()
            ):
                break
            if time.monotonic() >= deadline:
                raise RuntimeError("no video frames received")
            time.sleep(0.2)
        else:
            raise RuntimeError("screen capture failed to start")

        runner = subprocess.Popen(
            [
                "xterm", "-geometry", "108x32+0+0", "-fa", "DejaVu Sans Mono",
                "-fs", "12", "-bg", "black", "-fg", "white",
                "-e", "bash", "-c", TERMINAL,
            ],
            start_new_session=True,
        )
        try:
            while runner.poll() is None:
                if recorder.poll() is not None:
                    raise RuntimeError("screen capture ended during the run")
                time.sleep(0.25)
        finally:
            stop(runner)
    finally:
        try:
            recorder.communicate(input=b"q", timeout=20)
        finally:
            stop(recorder)

    status = int((out / "exit.txt").read_text())
    log = (out / "rendering.log").read_text(errors="replace").splitlines()
    print(*log[-40:], sep="\n")
    if status:
        return status
    if int((out / "tee-exit.txt").read_text()):
        raise RuntimeError("incomplete rendering log")
    if runner.returncode:
        return runner.returncode
    if recorder.returncode:
        raise RuntimeError("screen capture failed")
    codec = subprocess.check_output([
        "ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
        "stream=codec_name", "-of", "csv=p=0", str(video),
    ], text=True)
    if codec.strip() != "h264":
        raise RuntimeError("missing recorded video stream")
    for theme in ("Light", "Dark"):
        verdict = f"passed pointer_feedback ({theme})"
        if verdict not in log:
            raise RuntimeError(f"missing verdict: {verdict}")
    return 0


def terminate(signum, _frame):
    raise SystemExit(128 + signum)


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, terminate)
    sys.exit(record())
