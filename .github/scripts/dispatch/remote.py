"""The claude.ai routines API, through `claude mcp serve` (#1569).

A cloud coder is a one-off routine. Its API lives behind Claude Code's
`RemoteTrigger` tool, which adds the claude.ai login's OAuth token in-process,
so the token never reaches a shell, a script or the repository. Three ways in
were tried on 2026-10-29 (Claude Code 2.1.312), and this is the one that works
from a script:

- `claude --cloud "<task>"` starts a cloud session only from an interactive
  terminal ("To start a new cloud session, run from a TTY"), and opens it in that
  terminal; with `-p` it only messages an existing session. An orchestrator's
  shell has no TTY. `--environment` takes only self-hosted `ccpool_` ids.
- A headless `claude -p --tools=RemoteTrigger` session works, but a model copies
  the body, which is a chance to change it, and it costs a model call.
- `claude mcp serve` lists `RemoteTrigger` among its tools. A `tools/call` over
  its stdio runs the tool with the login's token and no model in between, so
  the call is exactly the body this package built. That is what [`call`] does.

The tool answers `{"status": <HTTP status>, "json": "<body>", "summary": "<text>"}`
as text, or an `isError` result naming what was wrong with the arguments. Only
`get_run_log` fills `summary`: its `json` is a small header (`session_id`,
`events_fetched`, `events_shown`, `next_cursor`) and the condensed log itself is
the summary ([`answer`]; `dispatch/runlog.py` reads it, #2452).
"""

from __future__ import annotations

import contextlib
import json
import subprocess
import threading
import time

#: Claude Code's own tools as an MCP server, over stdio.
SERVE = ("claude", "mcp", "serve")

#: The longest one [`call`] or [`answer`] may take in all: start-up plus one HTTP round trip.
#: Inside a [`Session`] the first request's deadline is what this leaves after start-up (as
#: one call's is), and each later request has the whole of it again, so a run of `n` requests
#: takes at most `n * TIMEOUT_SECONDS` (`dispatch/waiting.py` does that arithmetic).
TIMEOUT_SECONDS = 90

PROTOCOL = "2025-06-18"


class RemoteError(RuntimeError):
    """The routines API could not be reached, or refused the call."""


def _request(ident: int, method: str, params: dict) -> str:
    return json.dumps({"jsonrpc": "2.0", "id": ident, "method": method, "params": params}) + "\n"


def _answer(stdout, ident: int) -> dict:
    """The response to request `ident`, skipping notifications and other ids."""
    for line in stdout:
        try:
            message = json.loads(line)
        except json.JSONDecodeError:
            continue  # a log line on stdout is not the protocol
        if message.get("id") == ident:
            if "error" in message:
                raise RemoteError(f"claude mcp serve: {message['error'].get('message', message['error'])}")
            return message.get("result") or {}
    raise RemoteError("claude mcp serve ended without answering")


class Session:
    """One `claude mcp serve` process answering any number of calls (#2903).

    A start-up costs seconds, so a listing that follows many pages opens one session, not
    one process a page. Every way out ends the process: a clean exit, an error, a timeout
    (the first request is out of time `timeout` seconds after the start, the later ones each
    `timeout` after they are sent) and an interrupt. A session is callable like [`call`], so
    it stands where `remote.call` does.
    """

    def __init__(self, command: tuple[str, ...] | None = None, timeout: float = TIMEOUT_SECONDS):
        self.command, self.timeout = command or SERVE, timeout
        self.process, self.ident, self.started, self.first = None, 1, 0.0, True

    def __enter__(self) -> "Session":
        self.started = time.monotonic()
        try:
            self.process = subprocess.Popen(list(self.command), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                            stderr=subprocess.DEVNULL, text=True)
        except FileNotFoundError as missing:
            raise RemoteError(f"{self.command[0]} is not installed: {missing}") from missing
        try:
            self._ask("initialize", {"protocolVersion": PROTOCOL, "capabilities": {},
                                     "clientInfo": {"name": "rusty-dispatch", "version": "1"}})
            self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
        except BaseException:
            self.__exit__(None, None, None)
            raise
        return self

    def __exit__(self, *_) -> None:
        process = self.process
        if process.stdin and not process.stdin.closed:
            try:
                process.stdin.close()
            except OSError:
                pass  # the pipe is already broken; the kill below is what ends it
        process.kill()
        process.wait()
        process.stdout.close()

    def _ask(self, method: str, params: dict) -> dict:
        """One request and its answer, killed if it outlasts the timeout."""
        ident, self.ident = self.ident, self.ident + 1
        limit = self.timeout
        if method == "tools/call" and self.first:  # the deadline that began at start-up
            limit = max(self.timeout - (time.monotonic() - self.started), 0.0)
        self.first = self.first and method == "initialize"
        timer = threading.Timer(limit, self.process.kill)
        timer.start()
        try:
            self.process.stdin.write(_request(ident, method, params))
            self.process.stdin.flush()
            return _answer(self.process.stdout, ident)
        except (BrokenPipeError, OSError) as broken:
            raise RemoteError(f"claude mcp serve: {broken}") from broken
        finally:
            timer.cancel()

    def answer(self, arguments: dict) -> tuple[int, object, str]:
        """[`answer`] on this session."""
        result = self._ask("tools/call", {"name": "RemoteTrigger", "arguments": arguments})
        text = "".join(part.get("text", "") for part in result.get("content") or [])
        if result.get("isError"):
            raise RemoteError(f"RemoteTrigger refused the call: {text}")
        try:
            told = json.loads(text)
            body = told.get("json")
            return int(told["status"]), json.loads(body) if body else None, str(told.get("summary") or "")
        except (json.JSONDecodeError, KeyError, TypeError, ValueError) as odd:
            raise RemoteError(f"RemoteTrigger answered something unexpected: {text[:300]}") from odd

    def call(self, arguments: dict) -> tuple[int, object]:
        """[`call`] on this session."""
        status, body, _ = self.answer(arguments)
        return status, body

    __call__ = call


def reuse(ask):
    """A context yielding a callable with [`call`]'s signature and errors that answers a run of
    calls: one [`Session`] when `ask` is [`call`] (every page of a listing shares one process),
    else `ask` itself, a fake."""
    return Session() if ask is call else contextlib.nullcontext(ask)


def call(arguments: dict, command: tuple[str, ...] | None = None, timeout: float = TIMEOUT_SECONDS) -> tuple[int, object]:
    """Run `RemoteTrigger` with `arguments`; the HTTP status and the parsed body.

    Raises [`RemoteError`] when `claude` is missing, times out, or the tool
    refuses the arguments. A non-2xx status is returned, not raised: the caller
    says what it meant.
    """
    status, body, _ = answer(arguments, command, timeout)
    return status, body


def answer(arguments: dict, command: tuple[str, ...] | None = None,
           timeout: float = TIMEOUT_SECONDS) -> tuple[int, object, str]:
    """[`call`], and the answer's `summary` text too (`""` when it has none)."""
    with Session(command, timeout) as session:
        return session.answer(arguments)
