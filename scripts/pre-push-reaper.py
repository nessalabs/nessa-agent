"""Run the pre-push hook as a child subreaper, the way CI's init does.

Some checks start processes that outlive their parent and assert they are
gone. A cloud sandbox's PID 1 does not reap orphans, so there they linger as
zombies; adopting and reaping them here keeps those checks honest.
"""

import ctypes
import os
import sys

PR_SET_CHILD_SUBREAPER = 36


def main():
    if ctypes.CDLL(None, use_errno=True).prctl(PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) != 0:
        os.execvp(sys.argv[1], sys.argv[1:])
    hook = os.fork()
    if hook == 0:
        os.execvp(sys.argv[1], sys.argv[1:])
    code = 1
    while True:
        try:
            pid, status = os.wait()
        except ChildProcessError:
            return code
        if pid == hook:
            code = os.waitstatus_to_exitcode(status)
            if code < 0:
                code = 128 - code


if __name__ == '__main__':
    sys.exit(main())
