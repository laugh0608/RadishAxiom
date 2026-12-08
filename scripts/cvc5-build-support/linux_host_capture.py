"""Capture the two pipes of one owned local CLI under a single monotonic deadline."""
from dataclasses import dataclass
import os
import selectors
import subprocess
import time


@dataclass(frozen=True)
class Pipes:
    stdout: bytes
    stderr: bytes
    stdout_eof: bool
    stderr_eof: bool
    problem: str | None


def read_pipes(child, deadline_ns, stdout_limit, stderr_limit, remaining_bytes):
    """The caller owns the pipes and terminates/reaps the client on failure."""
    buffers = [bytearray(), bytearray()]
    eof = [False, False]
    limits = (stdout_limit, stderr_limit)
    problem = None
    try:
        with selectors.DefaultSelector() as selector:
            for index, stream in enumerate((child.stdout, child.stderr)):
                os.set_blocking(stream.fileno(), False)
                selector.register(stream, selectors.EVENT_READ, index)
            while selector.get_map() and problem is None:
                remaining_ns = deadline_ns - time.monotonic_ns()
                if remaining_ns <= 0:
                    problem = "deadline"
                    break
                for key, _ in selector.select(remaining_ns / 1e9):
                    if time.monotonic_ns() >= deadline_ns:
                        problem = "deadline"
                        break
                    index = key.data
                    stream_room = limits[index] - len(buffers[index])
                    room = min(stream_room, remaining_bytes)
                    # Read one extra byte to distinguish an exact fit followed by EOF.
                    try:
                        data = os.read(key.fd, min(65536, room + 1))
                    except BlockingIOError:
                        continue
                    if not data:
                        eof[index] = True
                        selector.unregister(key.fileobj)
                        continue
                    retained = min(room, len(data))
                    buffers[index].extend(memoryview(data)[:retained])
                    remaining_bytes -= retained
                    if len(data) > retained:
                        if room == stream_room:
                            problem = ("stdout-overflow", "stderr-overflow")[index]
                        else:
                            problem = "batch-byte-budget"
                        break
        if problem is None:
            # Pipe closure and process exit are independent observations.
            child.wait(timeout=max(0, deadline_ns - time.monotonic_ns()) / 1e9)
            if time.monotonic_ns() >= deadline_ns:
                problem = "deadline"
    except subprocess.TimeoutExpired:
        problem = "deadline"
    except OSError as exc:
        problem = f"capture-os-error:{exc.errno}"
    return Pipes(bytes(buffers[0]), bytes(buffers[1]), *eof, problem)
