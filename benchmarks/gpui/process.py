"""Size, time to the first frame and memory of the built programs, as JSON lines.

Arguments: the directory with the release programs. Windowed runs need DISPLAY (see run-gpui.sh).
"""

import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

programs = sys.argv[1]
counter = os.path.join(programs, "counter")
bench = os.path.join(programs, "bench")
# Files that only a machine without a GPU, or only a window, brings in.
DRIVER = ("libvulkan", "libLLVM", "libgallium", "lvp", "libdrm", "/SYSV", "/memfd:")


def line(**fields):
    print(json.dumps(fields), flush=True)


def size():
    with tempfile.TemporaryDirectory() as directory:
        copy = os.path.join(directory, "counter")
        shutil.copy(counter, copy)
        subprocess.run(["strip", copy], check=True)
        line(metric="stripped_size", program="counter", bytes=os.path.getsize(copy))


def first_frame():
    runs = []
    for _ in range(5):
        env = dict(os.environ, T0=str(time.time_ns()))
        out = subprocess.run(
            [bench, "first-frame"], env=env, check=True, capture_output=True, timeout=60
        )
        runs.append(json.loads(out.stdout.splitlines()[-1]))
    line(
        metric="first_frame",
        program="counter",
        mode="xvfb+llvmpipe",
        drawn_ms=statistics.median(run["drawn_ms"] for run in runs),
        presented_ms=statistics.median(run["presented_ms"] for run in runs),
        runs=len(runs),
        note="from just before the process is started; drawn: first Window::draw painted; "
        "presented: the next frame callback after it",
    )


def mappings(pid):
    """(rss, pss) in kB of the driver's mappings and of all others."""
    sums = {"driver": [0, 0], "other": [0, 0]}
    kind = "other"
    with open(f"/proc/{pid}/smaps") as smaps:
        for row in smaps:
            fields = row.split()
            if "-" in fields[0] and not fields[0].endswith(":"):
                path = " ".join(fields[5:])
                kind = "driver" if any(name in path for name in DRIVER) else "other"
            elif fields[0] == "Rss:":
                sums[kind][0] += int(fields[1])
            elif fields[0] == "Pss:":
                sums[kind][1] += int(fields[1])
    return sums


def memory(program, command, mode):
    env = dict(os.environ)
    if mode == "headless":
        env["GPUI_HEADLESS"] = "1"
    process = subprocess.Popen(command, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        time.sleep(2)
        if process.poll() is not None:
            sys.exit(f"{program} ({mode}) stopped with {process.returncode}")
        sums = mappings(process.pid)
    finally:
        process.kill()
        process.wait()
    mb = lambda kb: round(kb / 1024, 1)
    line(
        metric="memory",
        program=program,
        mode=mode,
        rss_mb=mb(sums["driver"][0] + sums["other"][0]),
        pss_mb=mb(sums["driver"][1] + sums["other"][1]),
        driver_mapped_rss_mb=mb(sums["driver"][0]),
        driver_mapped_pss_mb=mb(sums["driver"][1]),
        note="2 s after start; driver_mapped: Vulkan, LLVM and shared-memory mappings only, "
        "the driver's heap allocations are not separable",
    )


size()
first_frame()
for mode in ("xvfb+llvmpipe", "headless"):
    memory("counter", [counter], mode)
    memory("rustyui_1000", [bench, "idle", "rustyui", "1000"], mode)
    memory("gpui_raw_1000", [bench, "idle", "gpui_raw", "1000"], mode)
