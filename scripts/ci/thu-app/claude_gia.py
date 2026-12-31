#!/usr/bin/env python3
"""Claude Code's stand-in for the trial. It is started as the app starts the
real one, connects to the server it is told of, looks at everything and
condemns the passages in `claude-cham.json` beside its log. Nothing is sent
anywhere.

CLAUDE_GIA is a folder: `claude-cham.json` says what to do, and what was asked
and seen is left there.
"""
import base64
import json
import os
import pathlib
import subprocess
import sys
import time

HERE = pathlib.Path(os.environ["CLAUDE_GIA"])


def ends(text, bad=False):
    sys.stdout.buffer.write(json.dumps({"type": "result", "subtype": "success", "is_error": bad, "result": text, "num_turns": 5,
                                        "usage": {"input_tokens": 100, "output_tokens": 20}}).encode() + b"\n")
    sys.stdout.flush()
    sys.exit(int(bad))


def main():
    args = sys.argv[1:]
    if args[:2] == ["auth", "status"]:
        print(json.dumps({"loggedIn": True, "email": "khong-ai@example.com"}))
        return
    do = json.loads((HERE / "claude-cham.json").read_text(encoding="utf-8"))
    said = {"args": args, "asked": sys.stdin.buffer.read().decode("utf-8"), "cwd": os.getcwd(), "beside": os.listdir(".")}
    (HERE / "claude-hoi.json").write_text(json.dumps(said, ensure_ascii=False), encoding="utf-8")
    if do.get("spent"):
        ends("You've hit your limit · resets 3pm", True)
    if do.get("hangs"):
        (HERE / "claude-pid").write_text(str(os.getpid()))
        time.sleep(300)
    servers = json.loads(pathlib.Path(args[args.index("--mcp-config") + 1]).read_text(encoding="utf-8"))["mcpServers"]
    (one,) = servers.values()
    child = subprocess.Popen([one["command"], *one["args"]], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    nth = 0

    def ask(method, params):
        nonlocal nth
        nth += 1
        child.stdin.write(json.dumps({"jsonrpc": "2.0", "id": nth, "method": method, "params": params}).encode() + b"\n")
        child.stdin.flush()
        while True:
            line = json.loads(child.stdout.readline())
            if line.get("id") == nth:
                return line["result"]

    def call(name, more):
        return ask("tools/call", {"name": name, "arguments": more})

    ask("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "gia", "version": "0"}})
    child.stdin.write(b'{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
    tools = ask("tools/list", {})
    seen = {"tools": tools["tools"]}
    seen["read"] = call("review_read", {})["content"][0]["text"]
    rows = [json.loads(line) for line in seen["read"].splitlines()[1:]]
    for start in range(1, len(rows) + 1, 12):
        words, picture = call("review_sheet", {"from": start})["content"]
        seen[f"sheet{start}"] = words["text"]
        (HERE / f"claude-bang-{start}.jpg").write_bytes(base64.b64decode(picture["data"]))
    marks = []
    for row in rows:
        mark = {"n": row["n"], "verdict": "good"}
        for verdict in ("replace", "look"):
            told = do.get(verdict, {}).get(str(row["n"]))
            if told:
                mark = {"n": row["n"], "verdict": verdict, "why": "Hình không đúng người", "weight": told,
                        "see": row.get("show") or row["says"]}
        marks.append(mark)
    seen["lacking"] = call("review_write", {"marks": marks[1:]})
    seen["written"] = call("review_write", {"marks": marks})
    child.stdin.close()
    child.wait(20)
    (HERE / "claude-thay.json").write_text(json.dumps(seen, ensure_ascii=False), encoding="utf-8")
    ends("Xong.")


main()
