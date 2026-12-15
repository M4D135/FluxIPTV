"""Bound a simulator command and stop its own process group on cancellation."""
import os
import signal
import subprocess
import sys


def run(seconds, command, **options):
    process = None
    cancelled = None

    def interrupt(signum, frame):
        nonlocal cancelled
        cancelled = 128 + signum
        if process is not None:
            raise KeyboardInterrupt

    signals = (signal.SIGINT, signal.SIGHUP, signal.SIGTERM)
    previous = {sig: signal.signal(sig, interrupt) for sig in signals}
    try:
        process = subprocess.Popen(command, start_new_session=True, **options)
        if cancelled:
            raise KeyboardInterrupt
        status = process.wait(timeout=seconds)
        return status if status >= 0 else 128 - status
    except (subprocess.TimeoutExpired, KeyboardInterrupt):
        for sig in signals:
            signal.signal(sig, signal.SIG_IGN)
        print("Timed out or interrupted:", command[0], file=sys.stderr)
        try:
            os.killpg(process.pid, signal.SIGTERM)
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                pass
            # A child can outlive a group leader that honored SIGTERM.
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait()
        return cancelled or 124
    finally:
        for sig, handler in previous.items():
            signal.signal(sig, handler)


if __name__ == "__main__":
    sys.exit(run(float(sys.argv[1]), sys.argv[2:]))
