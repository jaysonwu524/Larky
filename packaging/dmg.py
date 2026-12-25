"""Check a newly created disk image, allowing a short wait for macOS to release it."""
import os
import subprocess
import sys
import time


def verify_image(path):
    cmd = ["hdiutil", "verify", str(path)]
    env = {**os.environ, "LC_ALL": "C", "LANG": "C"}
    delays = iter((1, 2, 4, 8))
    while True:
        result = subprocess.run(cmd, env=env, stderr=subprocess.PIPE, text=True)
        if result.returncode == 0:
            sys.stderr.write(result.stderr)
            return
        delay = next(delays, None)
        if delay is None or "Resource temporarily unavailable" not in result.stderr:
            sys.stderr.write(result.stderr)
            result.check_returncode()
        print(f"Disk image temporarily busy. Retrying verification in {delay}s.", flush=True)
        time.sleep(delay)


if __name__ == "__main__":
    verify_image(sys.argv[1])
