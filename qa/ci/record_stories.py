# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Run the gallery on a private Xvfb display and retain its video on failure."""

import os
from pathlib import Path
import signal
import subprocess
import sys
import time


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
    os.environ["QA_DISPLAY"] = display
    stories = os.environ["QA_STORIES"].split()
    if not stories or (stories != ["--all"] and any(s.startswith("-") for s in stories)):
        raise ValueError("provide story names or --all")

    out = Path("out")
    out.mkdir(exist_ok=True)
    video = out / "stories.mp4"
    progress = Path(os.environ["RUNNER_TEMP"]) / "stories-progress.txt"
    recorder = subprocess.Popen([
        "ffmpeg", "-hide_banner", "-loglevel", "error", "-nostats", "-stdin",
        "-progress", str(progress), "-f", "x11grab", "-framerate", "10",
        "-video_size", "1600x2600", "-i", display, "-an", "-vf", "scale=1200:1950",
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
            ["target/debug/qa-runner", "run", *stories], start_new_session=True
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
    return 0


def terminate(signum, _frame):
    raise SystemExit(128 + signum)


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, terminate)
    sys.exit(record())
