"""Production IPC identity and cross-folder error recovery. No USB output or input injection."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "examples"))
from k500_api import request


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", required=True)
    args = parser.parse_args()
    out = ROOT / "test-output" / f"startup-{os.getpid()}"
    bundled, foreign = out / "bundled", out / "foreign"
    bundled.mkdir(parents=True)
    foreign.mkdir()
    host_exe = bundled / "kbestboard-host.exe"
    shutil.copy2((ROOT / args.host).resolve(), host_exe)
    framework = Path(os.environ["WINDIR"]) / "Microsoft.NET/Framework64/v4.0.30319"
    references = [framework / name for name in
                  ["System.dll", "System.Core.dll", "System.Xaml.dll", "System.Web.Extensions.dll"]]
    references += [framework / "WPF" / name for name in
                   ["PresentationCore.dll", "PresentationFramework.dll", "WindowsBase.dll"]]
    for directory in [bundled, foreign]:
        subprocess.run(
            [str(framework / "csc.exe"), "/nologo", "/target:exe", "/platform:x64",
             "/codepage:65001", f"/out:{directory / 'KBestboard.exe'}"]
            + [f"/reference:{path}" for path in references]
            + [f"/resource:{path},locale.{path.name}" for path in (ROOT / "locales").glob("*.json")]
            + [str(ROOT / path) for path in
               ["editor/Infrastructure.cs", "editor/I18n.cs", "tests/StartupTest.cs"]],
            check=True, creationflags=subprocess.CREATE_NO_WINDOW,
        )
    pipe = f"KBestboard-startup-{os.getpid()}"
    with (out / "fixture.log").open("w", encoding="utf8") as log:
        host = subprocess.Popen(
            [str(host_exe), "--headless", "--no-lighting", "--pipe", pipe,
             "--data", str(out / "data")], stdout=log, stderr=log,
            creationflags=subprocess.CREATE_NO_WINDOW,
        )
        try:
            # No --test-signals: Python must remain an untrusted external client.
            for _ in range(60):
                try:
                    request(pipe, dict(op="hello"))
                    raise AssertionError("External hello unexpectedly granted access")
                except OSError:
                    time.sleep(.1)
                except RuntimeError:
                    break
            else:
                raise AssertionError("Fixture host did not start")

            def call(directory, op):
                result = subprocess.run(
                    [str(directory / "KBestboard.exe"), pipe, op],
                    capture_output=True, text=True, encoding="utf-8-sig", timeout=5,
                    check=True, creationflags=subprocess.CREATE_NO_WINDOW,
                )
                return json.loads(result.stdout)

            assert call(bundled, "hello")["kind"] == "approved"
            start = time.monotonic()
            mismatch = call(foreign, "hello")
            assert mismatch["kind"] == "host_location", mismatch
            assert Path(mismatch["editor"]).samefile(bundled / "KBestboard.exe")
            assert time.monotonic() - start < 3, "Wrong copy retried instead of reporting its host"
            assert call(foreign, "status")["kind"] == "denied"
            assert not (out / "data/permissions.json").exists(), "Startup changed consent"
            assert host.poll() is None
        finally:
            host.terminate()
            host.wait(timeout=5)
    print("Startup identity validated: bundled editor accepted; other copy located without granting access; no consent changed.")


if __name__ == "__main__":
    main()
