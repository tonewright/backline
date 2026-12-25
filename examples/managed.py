# SPDX-FileCopyrightText: 2026 stringwright
# SPDX-License-Identifier: GPL-3.0-or-later

"""Independent launcher consuming activation v1. Uses only Python's standard library and Backline's CLI."""

import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile

from external import dispatch, fixture


def environment(scratch):
    if os.name == "nt":
        return {"kind": "windows"}
    # A disposable prefix mapping. A real launcher selects an existing prefix and guest account.
    prefix = scratch / "prefix"
    for folder in ["Roaming", "Local"]:
        (prefix / "drive_c/users/player/AppData" / folder).mkdir(parents=True)
    drives = prefix / "dosdevices"
    drives.mkdir()
    (drives / "c:").symlink_to("../drive_c")
    (drives / "g:").symlink_to(scratch)
    return dict(kind="proton", prefix=str(prefix), guest_user="player")


def adapter(contract, target, client, profile):
    """Replace this with the launcher's supported adapter. Reading inert text is the demo's activation."""
    if (contract["v"], contract["target"], contract["game"], contract["placement"]) != (
        1, target, "example", "managed_external"
    ):
        raise RuntimeError("Unsupported activation")
    directory = Path(contract["directory"])
    manifest = Path(contract["manifest"]).read_bytes()
    if hashlib.sha256(manifest).hexdigest() != contract["manifest_sha256"]:
        raise RuntimeError("Manifest changed")
    release = json.loads(manifest)
    if release != contract["release"] or release["version"] != "demo-1":
        raise RuntimeError("Unexpected release")
    artifact, = release["artifacts"]
    if artifact["destination"] != "backline-example.txt":
        raise RuntimeError("Unsupported layout")
    marker = (directory / artifact["destination"]).read_bytes()
    if marker != b"demo-1" or hashlib.sha256(marker).hexdigest() != artifact["sha256"]:
        raise RuntimeError("Unknown demo runtime")
    print("Selected", marker.decode(), "at", contract["guest_directory"])
    return [client, *profile["arguments"]]


def run(binary, scratch):
    rpc, env, root, mods, client, arguments = fixture(binary, scratch)
    caps = rpc("capabilities")
    if 1 not in caps.get("activation", []) or "managed_external" not in caps["placements"]:
        raise RuntimeError("This Backline lacks managed activation v1")

    # Show actionable conflicts before acquiring anything. This fixture then starts with both tools off.
    tools = [dict(id=name, claims=["dxgi"]) for name in ("overlay", "upscaler")]
    profile = dict(arguments=arguments, tools=tools)
    issues = rpc("conflicts", game="example", profile=profile)["conflicts"]
    if not issues:
        raise RuntimeError("Expected an exclusive slot conflict")
    print("Review before install", issues)
    profile = dict(arguments=arguments, tools=[])
    if rpc("conflicts", game="example", profile=profile)["conflicts"]:
        raise RuntimeError("Unresolved tool conflicts")

    selection = dict(game="example", root=str(root), library=str(mods),
                     environment=environment(scratch), placement="managed_external")
    target = rpc("register", selection=selection)["target"]

    def commit(action, **fields):
        intent = dict(action=action, **fields)
        plan = rpc("plan", target=target, intent=intent)
        if not plan["ready"]:
            raise RuntimeError(plan["preview"]["steps"])
        # Only the disposable fixture auto-approves. Show the steps and affected bindings in a real UI.
        return rpc("apply", target=target, intent=intent, revision=plan["preview"]["revision"])

    rpc("stage", game="example", release="demo-1", directory=str(scratch))
    commit("ensure", release="demo-1")
    hold = rpc("prepare_activation", target=target, release="demo-1", profile=profile)
    try:
        command = adapter(hold["activation"], target, client, profile)
        if list(root.iterdir()) != [client]:
            raise RuntimeError("Unexpected game-local deployment")
    except Exception:
        rpc("cancel", target=target, token=hold["token"])
        raise

    # A lost begin reply is ambiguous. Never retry the start. Reconcile using status and the owner.
    sent = rpc("begin_activation", target=target, token=hold["token"], profile=profile)
    # A production adapter saves the session privately before invoking its runner exactly once.
    dispatch(rpc, target, sent, command, env)
    commit("disable")
    commit("remove")
    rpc("unregister", target=target)
    cleanup = rpc("collection", game="example")
    rpc("collect", game="example", revision=cleanup["revision"])
    if Path(hold["activation"]["directory"]).exists() or list(root.iterdir()) != [client]:
        raise RuntimeError("Unexpected files after collection")
    print("Observed the client and collected the unpinned runtime.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        run(Path(sys.argv[1]).resolve(strict=True), Path(folder).resolve())
