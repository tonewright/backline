# SPDX-FileCopyrightText: 2026 stringwright
# SPDX-License-Identifier: GPL-3.0-or-later

"""Exercise real signed artifacts in disposable installations without loading a DLL."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time


def check(base, exe, source, version):
    home = base / "home"
    roaming = home / "Roaming"
    roaming.mkdir(parents=True)
    env = dict(os.environ, LOCALAPPDATA=str(home), OVERTONE_HOME=str(home),
               XDG_STATE_HOME=str(home), HOME=str(home))
    environment = {"kind": "windows"}
    if os.name != "nt":
        prefix = base / "pfx"
        roaming = prefix / "drive_c/users/user/AppData/Roaming"
        roaming.mkdir(parents=True)
        (roaming.parent / "Local").mkdir()
        (prefix / "dosdevices").mkdir()
        (prefix / "dosdevices/c:").symlink_to("../drive_c")
        (prefix / "dosdevices/g:").symlink_to(base)
        environment = dict(kind="proton", prefix=str(prefix), guest_user="user")
    library = base / "mods"
    library.mkdir()

    def request(op, **fields):
        return json.dumps(dict(v=1, id="test", request=dict(op=op, **fields))).encode()

    def rpc(op, **fields):
        run = subprocess.run([exe, "rpc"], input=request(op, **fields),
                             stdout=subprocess.PIPE, env=env, cwd=base, timeout=180)
        reply = json.loads(run.stdout)
        if run.returncode or reply["status"] != "ok":
            raise RuntimeError((op, reply))
        return reply["result"]

    def commit(action, **args):
        intent = dict(action=action, **args)
        plan = rpc("plan", target=target, intent=intent)
        assert plan["ready"], plan
        return rpc("apply", target=target, intent=intent, revision=plan["preview"]["revision"])

    def configure(edit):
        plan = rpc("settings", target=target, edit=edit)
        rpc("configure", target=target, edit=edit, revision=plan["revision"])
        assert not rpc("settings", target=target, edit=edit)["changed"]

    for game in ["wuwa", "zzz"]:
        selection = dict(game=game, release=version, directory=source)
        release = rpc("resolve", **selection)
        rpc("stage", **selection)
        assert not rpc("missing", game=game, release=version)["artifacts"]
        root = base / game
        root.mkdir()
        dest = root
        if game == "wuwa":
            (root / "Wuthering Waves.exe").touch()
            dest = root / "Client/Binaries/Win64"
            dest.mkdir(parents=True)
            (dest / "Client-Win64-Shipping.exe").touch()
            (root / "Client/Content/HD").mkdir(parents=True)
            config = root / "Client/Config/UserEngine.ini"
            config.parent.mkdir()
            config.write_bytes(b"[ConsoleVariables]\r\n; keep\r\n")
        else:
            (root / "ZenlessZoneZero.exe").touch()
        target = rpc("register", selection=dict(game=game, root=str(root),
                     environment=environment, library=str(library)))["target"]
        configure("paths")
        args = ["-dx12", "-krqlv=hd"] if game == "wuwa" else ["-force-d3d12"]
        rpc("preflight", target=target, arguments=args)
        assert (roaming / "Overtone/settings.ini").is_file()
        if game == "wuwa":
            configure("console")
            configure("remove_console")
            assert config.read_bytes() == b"[ConsoleVariables]\r\n; keep\r\n"

        original = b"original compiler"
        compiler = dest / "dxcompiler.dll"
        compiler.write_bytes(original)
        ensure = dict(action="ensure", release=version)
        plan = rpc("plan", target=target, intent=ensure)["preview"]
        # Stop just this child during a provisional write, then reopen the store.
        with subprocess.Popen([exe, "rpc"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              env=env, cwd=base) as worker:
            worker.stdin.write(request("apply", target=target, intent=ensure, revision=plan["revision"]))
            worker.stdin.close()
            deadline = time.monotonic() + 180
            while worker.poll() is None and time.monotonic() < deadline:
                if any(dest.glob(".backline-*.tmp")):
                    break
                time.sleep(0.001)
            worker.kill()
            worker.wait(timeout=10)
        assert rpc("status", target=target)["recovery_required"]
        rpc("recover", target=target)
        rpc("recover", target=target)
        assert compiler.read_bytes() == original and not list(dest.glob(".backline-*.tmp"))
        commit(**ensure)
        (dest / "d3d12.dll").unlink()
        commit("repair")
        compiler.write_bytes(b"game patch")
        commit("migrate", release=version, addons=[])
        original = b"game patch"
        hold = rpc("prepare_current", target=target, release=version)
        rpc("cancel", target=target, token=hold["token"])
        commit("remove")
        assert compiler.read_bytes() == original
        rpc("unregister", target=target)
        binding = dict(game=game, root=str(root), environment=environment, library=str(library))
        target = rpc("register", selection=dict(binding, placement="managed_external"))["target"]
        before = {p.relative_to(root): p.read_bytes() for p in root.rglob("*") if p.is_file()}
        profile = dict(arguments=args, tools=[])
        commit(**ensure)
        hold = rpc("prepare_activation", target=target, release=version, profile=profile)
        contract = hold["activation"]
        assert contract["release"] == release
        manifest = Path(contract["manifest"]).read_bytes()
        assert hashlib.sha256(manifest).hexdigest() == contract["manifest_sha256"]
        assert json.loads(manifest) == release
        if os.name != "nt":
            assert contract["guest_directory"].lower().startswith("g:\\")
        for item in release["artifacts"]:
            path = Path(contract["directory"]) / item["destination"]
            assert hashlib.sha256(path.read_bytes()).hexdigest() == item["sha256"]
        rpc("cancel", target=target, token=hold["token"])
        commit("disable")
        commit("remove")
        cleanup = rpc("collection", game=game)
        assert len(cleanup["removable"]) == 1
        rpc("collect", game=game, revision=cleanup["revision"])
        assert not Path(contract["directory"]).exists()
        assert before == {p.relative_to(root): p.read_bytes() for p in root.rglob("*") if p.is_file()}
        rpc("unregister", target=target)
        target = rpc("register", selection=binding)["target"]

        # A previous installer left a pinned compiler, its backup and exact signed proxies.
        legacy = dest / "overtone-chain/kept/game"
        legacy.mkdir(parents=True)
        shutil.copyfile(compiler, legacy / compiler.name)
        for item in release["artifacts"]:
            if item["destination"].endswith(".dll"):
                shutil.copyfile(Path(source) / item["name"], dest / item["destination"])
        commit("migrate", release=version, addons=[])
        commit("remove")
        assert compiler.read_bytes() == original
        if game == "wuwa":
            companion = dest / "ReShade.ini"
            companion.write_bytes(b"untouched")
            tools = {"dxgi": b"ReShade ReShadeRegisterAddon", "d3d12": b"OptiScaler"}
            addons = []
            for proxy, data in tools.items():
                (dest / (proxy + ".dll")).write_bytes(data)
                addons.append(dict(tool=data.split()[0].decode().lower(), proxy=proxy,
                                   sha256=hashlib.sha256(data).hexdigest()))
            commit("migrate", release=version, addons=addons)
            assert not rpc("inspect", target=target)["conflicts"]
            assert len(rpc("status", target=target)["addons"]) == 2
            for enabled in (False, True):
                commit("set_addon", proxy="dxgi", enabled=enabled)
            commit("remove")
            for proxy, data in tools.items():
                assert (dest / (proxy + ".dll")).read_bytes() == data
            assert companion.read_bytes() == b"untouched"
            # Import an existing loose ReShade and a previously disabled independent tool.
            (dest / "dxgi.dll").rename(dest / "dxgi.reshade.dll")
            (dest / "d3d12.dll").rename(dest / "winmm.dll.disabled")
            for item in release["artifacts"]:
                if item["destination"] in ("dxgi.dll", "d3d12.dll"):
                    shutil.copyfile(Path(source) / item["name"], dest / item["destination"])
            commit("migrate", release=version, addons=addons)
            commit("remove")
            assert (dest / "winmm.dll.disabled").read_bytes() == tools["d3d12"]
            assert (dest / "dxgi.dll").read_bytes() == tools["dxgi"]
            assert not (dest / "d3d12.dll").exists()
        rpc("unregister", target=target)
        print(game, version, "passed")


if __name__ == "__main__":
    if len(sys.argv) != 4 or not __debug__:
        sys.exit("python tools/check_release.py CLI RELEASE_DIRECTORY VERSION (assertions required)")
    with tempfile.TemporaryDirectory() as scratch:
        check(Path(scratch).resolve(), str(Path(sys.argv[1]).resolve()), str(Path(sys.argv[2]).resolve()), sys.argv[3])
