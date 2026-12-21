"""Crash/hang containment fixtures. No physical output or synthetic input."""
import argparse
import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "examples"))
from k500_api import request, layer


def run(exe, fault, out):
    pipe = f"K500-reliability-{os.getpid()}-{fault}"
    data = out / fault
    data.mkdir(parents=True, exist_ok=True)
    log = (data / "fixture.log").open("w", encoding="utf8")
    host = subprocess.Popen(
        [str(exe), "--headless", "--no-lighting", "--test-signals", "--pipe", pipe,
         "--data", str(data), "--capture-test-fault", fault],
        stdout=log, stderr=log, creationflags=subprocess.CREATE_NO_WINDOW,
    )
    call = lambda op, **kw: request(pipe, dict(op=op, **kw))
    child_handle = None
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    kernel.OpenProcess.restype = wintypes.HANDLE
    kernel.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    try:
        for _ in range(80):
            try:
                hello = call("hello")
                break
            except OSError:
                time.sleep(.1)
        else:
            raise AssertionError("Fixture host did not start")
        assert hello["features"]["software_only"]
        screen = layer("screen")
        screen["mask"] = [1]
        animated = layer("rainbow")
        animated["color_mode"] = "rgb"
        audio = layer("audio_pulse")
        audio["mask"] = [1]
        # Audio demand also starts the helper on CI machines without a capture desktop.
        scene = dict(name="Software resilience", layers=[animated, screen, audio], blackout=[])
        deadline = time.monotonic() + 28
        frames, latencies = set(), []
        while time.monotonic() < deadline:
            start = time.monotonic()
            status = call("status", preview_scene=scene)
            latencies.append(time.monotonic() - start)
            assert not status["lighting"]["connected"] and status["lighting"]["sent"] == 0
            assert host.poll() is None, "Capture failure killed the parent"
            frames.add(tuple(status["frame"]["colors"][2]))
            worker = status["capture_worker"]
            if worker["phase"] == "faulted":
                break
            time.sleep(.08)
        else:
            raise AssertionError("Capture retries did not stop: " + str(worker))
        assert worker["pid"] is None
        assert worker["restarts"] == 3, worker
        assert len(frames) > 5, "Independent animation froze"
        assert max(latencies) < 2, latencies
        before = worker["restarts"]
        call("retry_capture")
        for _ in range(40):
            s = call("status", preview_scene=scene)
            if s["capture_worker"]["restarts"] > before:
                if s["capture_worker"]["pid"]:
                    child_handle = kernel.OpenProcess(0x100000, False, s["capture_worker"]["pid"])
                break
            time.sleep(.08)
        else:
            raise AssertionError("Explicit retry did not resume capture")
        return dict(fault=fault, frames=len(frames), max_ipc_ms=round(max(latencies)*1000, 2),
                    worker=worker, physical_writes=0, input_injections=0)
    finally:
        host.terminate()
        host.wait(timeout=5)
        if child_handle:
            try:
                assert kernel.WaitForSingleObject(child_handle, 3000) == 0, "Capture child survived its parent"
            finally:
                kernel.CloseHandle(child_handle)
        log.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", default="dist/KBestboard-1.2.1/kbestboard-host.exe")
    args = parser.parse_args()
    out = ROOT / "test-output" / f"reliability-{os.getpid()}"
    out.mkdir(parents=True, exist_ok=True)
    results = [run((ROOT / args.host).resolve(), fault, out) for fault in ["exit", "hang"]]
    result = dict(ok=True, checks=results)
    (out / "results.json").write_text(json.dumps(result, indent=2), encoding="utf8")
    print(json.dumps(result, indent=2))
