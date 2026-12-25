"""Run a separate-process launcher against an inert Backline installation."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import uuid


def call(binary, env, op, **args):
    identity = uuid.uuid4().hex
    message = {"v": 1, "id": identity, "request": {"op": op, **args}}
    reply = subprocess.run(
        [binary, "rpc"], input=json.dumps(message).encode(), env=env,
        stdout=subprocess.PIPE, timeout=30, check=True,
    )
    body = json.loads(reply.stdout)
    if body.get("v") != 1 or body.get("id") != identity or body.get("status") != "ok":
        raise RuntimeError(body)
    return body["result"]


def fixture(binary, scratch):
    root, mods = scratch / "game", scratch / "mods"
    root.mkdir()
    mods.mkdir()
    env = dict(os.environ, XDG_STATE_HOME=str(scratch), LOCALAPPDATA=str(scratch))
    # A renamed system utility stands in for a visible client process.
    client = root / "Backline-Example.exe"
    if os.name == "nt":
        shutil.copy2(Path(os.environ["SystemRoot"]) / "System32" / "ping.exe", client)
        arguments = ["-t", "127.0.0.1"]
    else:
        shutil.copy2("/bin/sleep", client)
        arguments = ["30"]

    def rpc(op, **args):
        return call(binary, env, op, **args)

    return rpc, env, root, mods, client, arguments


def dispatch(rpc, target, sent, command, env):
    if sent.get("dispatch_once") is not True:
        raise RuntimeError("No start authorization")
    with subprocess.Popen(command, stdout=subprocess.DEVNULL, env=env) as process:
        try:
            for _ in range(50):
                if rpc("observe", target=target, session=sent["session"])["activity"] == "running":
                    break
                time.sleep(0.05)
            else:
                raise RuntimeError("Client was not observed")
        finally:
            process.terminate()
            process.wait(timeout=5)

    if rpc("observe", target=target, session=sent["session"])["activity"] != "idle":
        raise RuntimeError("Handoff is unresolved")


def run(binary, scratch):
    rpc, env, root, mods, client, arguments = fixture(binary, scratch)
    if "example" not in rpc("capabilities")["games"]:
        raise RuntimeError("The installed Backline lacks the disposable example layout")
    target = rpc("register", selection={
        "game": "example", "root": str(root), "library": str(mods),
        "environment": {"kind": "windows"}, "placement": "game_local",
    })["target"]
    rpc("stage", game="example", release="demo-1", directory=str(scratch))
    intent = {"action": "ensure", "release": "demo-1"}
    plan = rpc("plan", target=target, intent=intent)
    if not plan["ready"]:
        raise RuntimeError(plan)
    hold = rpc("prepare_start", target=target, release="demo-1", revision=plan["preview"]["revision"])
    sent = rpc("begin_dispatch", target=target, token=hold["token"])
    dispatch(rpc, target, sent, [client, *arguments], env)
    intent = {"action": "remove"}
    plan = rpc("plan", target=target, intent=intent)
    rpc("apply", target=target, intent=intent, revision=plan["preview"]["revision"])
    rpc("unregister", target=target)
    if list(root.iterdir()) != [client]:
        raise RuntimeError("Unexpected files after removal")
    print("Observed the client, released the hold and restored the installation.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        run(Path(sys.argv[1]).resolve(strict=True), Path(folder))
