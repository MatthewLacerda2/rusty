"""#1569: `RemoteTrigger` is called over `claude mcp serve`'s stdio, and its answers read.

The server is faked by a small Python process speaking the same JSON-RPC, so
the protocol (initialize, then one `tools/call`) runs for real and offline.
"""

from __future__ import annotations

import json
import sys
import time
import unittest
from unittest import mock

from dispatch import remote

# A stand-in for `claude mcp serve`: answers `initialize`, then the tool call
# the way the mode in argv says.
FAKE = r'''
import json, os, sys
mode = sys.argv[1]
print("a log line, not the protocol", flush=True)
for line in sys.stdin:
    message = json.loads(line)
    ident = message.get("id")
    if message.get("method") == "initialize":
        print(json.dumps({"jsonrpc": "2.0", "id": ident, "result": {}}), flush=True)
    elif message.get("method") == "tools/call":
        if mode == "silent":
            sys.exit(0)
        arguments = message["params"]["arguments"]
        if mode == "refuse":
            result = {"content": [{"type": "text", "text": "create requires body"}], "isError": True}
        elif mode == "log":
            told = {"status": 200, "json": json.dumps({"next_cursor": None}), "summary": "[t] init: x"}
            result = {"content": [{"type": "text", "text": json.dumps(told)}]}
        elif mode == "pid":
            result = {"content": [{"type": "text", "text": json.dumps({"status": 200, "json": json.dumps({"pid": os.getpid()})})}]}
        elif mode == "garbage":
            result = {"content": [{"type": "text", "text": "not json"}]}
        else:
            body = json.dumps({"echo": arguments, "tool": message["params"]["name"]})
            result = {"content": [{"type": "text", "text": json.dumps({"status": 201, "json": body})}]}
        print(json.dumps({"jsonrpc": "2.0", "method": "notifications/progress"}), flush=True)
        print(json.dumps({"jsonrpc": "2.0", "id": ident, "result": result}), flush=True)
'''


# Starts up in 1.8 s, answers the first call after a hang or at once, every later call at once.
SLOW_START = r'''
import json, sys, time
time.sleep(1.8)
mode, calls = sys.argv[1], 0
for line in sys.stdin:
    message = json.loads(line)
    ident, method = message.get("id"), message.get("method")
    if method == "initialize":
        result = {}
    elif method == "tools/call":
        calls += 1
        if mode == "hang" and calls == 1:
            time.sleep(30)
        result = {"content": [{"type": "text", "text": json.dumps({"status": 200, "json": "{}"})}]}
    else:
        continue
    print(json.dumps({"jsonrpc": "2.0", "id": ident, "result": result}), flush=True)
'''


def serve(mode: str) -> tuple[str, ...]:
    return (sys.executable, "-c", FAKE, mode)


class Call(unittest.TestCase):
    def test_answers_the_status_and_the_parsed_body(self):
        status, body = remote.call({"action": "list"}, command=serve("ok"))
        self.assertEqual(status, 201)
        self.assertEqual(body, {"echo": {"action": "list"}, "tool": "RemoteTrigger"})

    def test_a_run_log_answers_its_summary_too(self):
        self.assertEqual(remote.answer({"action": "get_run_log"}, command=serve("log")),
                         (200, {"next_cursor": None}, "[t] init: x"))
        self.assertEqual(remote.answer({"action": "list"}, command=serve("ok"))[2], "")

    def test_a_refused_call_raises_with_the_reason(self):
        with self.assertRaisesRegex(remote.RemoteError, "create requires body"):
            remote.call({"action": "create"}, command=serve("refuse"))

    def test_a_server_that_ends_without_answering_raises(self):
        with self.assertRaisesRegex(remote.RemoteError, "without answering"):
            remote.call({"action": "list"}, command=serve("silent"))

    def test_an_answer_that_is_not_the_tools_shape_raises(self):
        with self.assertRaisesRegex(remote.RemoteError, "unexpected"):
            remote.call({"action": "list"}, command=serve("garbage"))

    def test_a_missing_claude_raises(self):
        with self.assertRaisesRegex(remote.RemoteError, "not installed"):
            remote.call({"action": "list"}, command=("rusty-no-such-binary-1569",))

    def test_a_hung_server_is_killed_at_the_timeout(self):
        hang = (sys.executable, "-c", "import time; time.sleep(60)")
        with self.assertRaises(remote.RemoteError):
            remote.call({"action": "list"}, command=hang, timeout=0.5)

    def test_the_request_is_json_rpc(self):
        request = json.loads(remote._request(2, "tools/call", {"name": "RemoteTrigger"}))
        self.assertEqual(request, {"jsonrpc": "2.0", "id": 2, "method": "tools/call",
                                   "params": {"name": "RemoteTrigger"}})


class Spawned:
    """`subprocess.Popen`, remembering each process it started."""

    real = remote.subprocess.Popen

    def __init__(self):
        self.started = []

    def __call__(self, *args, **kwargs):
        self.started.append(self.real(*args, **kwargs))
        return self.started[-1]

    def ended(self) -> bool:
        return all(process.poll() is not None for process in self.started)


class OneSession(unittest.TestCase):
    """#2903: every page of a listing is answered by one process, which is always ended."""

    def setUp(self):
        self.spawned = Spawned()
        patch = mock.patch.object(remote.subprocess, "Popen", self.spawned)
        patch.start()
        self.addCleanup(patch.stop)

    def test_one_process_serves_three_calls(self):
        with remote.Session(serve("pid")) as session:
            pids = {session.call({"action": "list"})[1]["pid"] for _ in range(3)}
        self.assertEqual(len(pids), 1)
        self.assertEqual(len(self.spawned.started), 1)

    def test_the_process_is_ended_after_the_last_call(self):
        with remote.Session(serve("ok")) as session:
            session.call({"action": "list"})
        self.assertTrue(self.spawned.ended())

    def test_the_process_is_ended_on_an_error(self):
        with self.assertRaises(remote.RemoteError), remote.Session(serve("refuse")) as session:
            session.call({"action": "list"})
        self.assertTrue(self.spawned.ended())

    def test_the_process_is_ended_on_a_timeout(self):
        hang = (sys.executable, "-c", "import time; time.sleep(60)")
        with self.assertRaises(remote.RemoteError), remote.Session(hang, timeout=0.5):
            pass
        self.assertTrue(self.spawned.ended())

    def test_the_process_is_ended_on_an_interrupt(self):
        with self.assertRaises(KeyboardInterrupt), remote.Session(serve("ok")) as session:
            session.call({"action": "list"})
            raise KeyboardInterrupt
        self.assertTrue(self.spawned.ended())

    def test_a_session_is_callable_like_remote_call(self):
        with mock.patch.object(remote, "SERVE", serve("ok")), remote.reuse(remote.call) as ask:
            self.assertEqual(ask({"action": "list"})[0], 201)

    def test_the_first_request_shares_one_deadline_with_the_start_up(self):
        # start-up takes 1.8 s of a 3 s budget; the call then has 1.2 s, and the server hangs on it
        slow = (sys.executable, "-c", SLOW_START, "hang")
        began = time.monotonic()
        with self.assertRaises(remote.RemoteError), remote.Session(slow, timeout=3.0) as session:
            session.call({"action": "list"})
        self.assertLess(time.monotonic() - began, 4.5)

    def test_a_later_request_has_a_deadline_of_its_own(self):
        slow = (sys.executable, "-c", SLOW_START, "answer")
        with remote.Session(slow, timeout=3.0) as session:
            session.call({"action": "list"})
            time.sleep(1.5)  # the start-up's budget is long gone
            self.assertEqual(session.call({"action": "list"})[0], 200)

    def test_a_fake_call_is_used_as_it_is(self):
        fake = lambda arguments: (200, {})
        with remote.reuse(fake) as ask:
            self.assertIs(ask, fake)
        self.assertEqual(self.spawned.started, [])


if __name__ == "__main__":
    unittest.main()
