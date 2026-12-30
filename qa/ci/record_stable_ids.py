# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Record stable ID tests and require every picker navigation test to pass."""

import os
from pathlib import Path
import signal
import subprocess
import sys
import time


PICKER_TESTS = (
    "long_picker_reveals_selection_and_keyboard_targets",
    "expanded_picker_keeps_a_row_on_resize_and_tracks_filtered_arrows",
    "long_picker_leaves_wheel_scroll_in_place",
    "compact_picker_reveals_list_after_scrolling_to_settings",
    "compact_picker_reveals_more_and_returns_to_last_model",
)

TERMINAL = r"""
set -eu
sleep 1
echo "Checkout: $(cat out/revision.txt)"
command=(cargo test --locked -p isonomic-ui-extra --features test-support --test stable_ids)
echo "$ ${command[*]}" | tee out/command.txt
sleep 2
set +e
"${command[@]}" 2>&1 | tee out/stable_ids.log
result=("${PIPESTATUS[@]}")
set -e
echo "${result[0]}" > out/exit.txt
echo "${result[1]}" > out/tee-exit.txt
echo "Checkout: $(cat out/revision.txt)"
cat out/command.txt
for name in "$@"; do
    grep -F -x "test $name ... ok" out/stable_ids.log || echo "No confirmed pass: $name"
done
grep '^test result:' out/stable_ids.log || echo "No suite result"
echo "Cargo exit: ${result[0]}"
sleep 5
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
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    (out / "revision.txt").write_text(revision + "\n")
    if revision != os.environ["GITHUB_SHA"]:
        raise RuntimeError("unexpected checkout")
    video = out / "stable_ids.mp4"
    progress = Path(os.environ["RUNNER_TEMP"]) / "stable_ids-progress.txt"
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
                "-e", "bash", "-c", TERMINAL, "stable_ids", *PICKER_TESTS,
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
    log = (out / "stable_ids.log").read_text(errors="replace").splitlines()
    print(*log[-40:], sep="\n")
    print(f"Cargo exit: {status}")
    if status:
        return status
    if int((out / "tee-exit.txt").read_text()):
        raise RuntimeError("incomplete stable_ids log")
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
    if not any(line.startswith("test result: ok.") for line in log):
        raise RuntimeError("missing successful suite result")
    for name in PICKER_TESTS:
        if f"test {name} ... ok" not in log:
            raise RuntimeError(f"missing pass for {name}")
    return 0


def terminate(signum, _frame):
    raise SystemExit(128 + signum)


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, terminate)
    sys.exit(record())
