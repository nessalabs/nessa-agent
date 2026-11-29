import argparse
import concurrent.futures
import datetime as dt
import http.client
import json
import os
from pathlib import Path
import platform
import plistlib
import re
import socket
import subprocess
import time


def command(*args):
    return subprocess.run(args, capture_output=True, text=True, timeout=8)


def exists(path):
    return os.path.lexists(path)


def guard(app, root, plist, staging, service):
    env = os.environ
    if (env.get("NESSA_109_ALLOW") != "1" or env.get("GITHUB_ACTIONS") != "true"
            or env.get("RUNNER_ENVIRONMENT") != "github-hosted"
            or platform.system() != "Darwin" or platform.machine() != "arm64"
            or os.getuid() == 0 or os.stat("/dev/console").st_uid != os.getuid()):
        raise SystemExit("Refused: requires an approved disposable hosted arm64 Aqua job")
    if command("/bin/launchctl", "print", f"gui/{os.getuid()}").returncode:
        raise SystemExit("Refused: GUI domain missing")
    roots = [Path(env[key]).resolve(strict=True) for key in ("GITHUB_WORKSPACE", "RUNNER_TEMP")]
    if (not any(base in app.parents for base in roots) or app.name != "Nessa.app"
            or str(app).startswith("/Volumes/") or "AppTranslocation" in app.parts):
        raise SystemExit("Refused: launch only the job-owned built Nessa.app")
    if any(exists(path) for path in (root, plist, staging, Path("/Applications/Nessa.app"))):
        raise SystemExit("Refused: Nessa profile, app, or service artifact already exists")
    if command("/bin/launchctl", "print", service).returncode == 0:
        raise SystemExit("Refused: service is already registered")
    signature = command("/usr/bin/codesign", "--display", "--verbose=4", str(app))
    if signature.returncode or "Signature=adhoc" not in signature.stderr:
        raise SystemExit("Refused: this collector only launches the ad-hoc supplement")
    with socket.socket() as port:
        port.bind(("127.0.0.1", 7420))


def request(path, timeout):
    conn = http.client.HTTPConnection("127.0.0.1", 7420, timeout=timeout)
    try:
        conn.request("GET", path)
        with conn.getresponse() as response:
            body = response.read(32769)
            if len(body) > 32768:
                return None
            return response.status, dict((k.lower(), v) for k, v in response.getheaders()), body
    except (OSError, http.client.HTTPException):
        return None
    finally:
        conn.close()


def matched(headers, fingerprint, generation, pid):
    return bool(pid and re.fullmatch(r"[0-9a-f]{64}", generation)
                and headers.get("x-nessa-runtime-fingerprint") == fingerprint
                and headers.get("x-nessa-service-generation") == generation
                and headers.get("x-nessa-process-id") == pid
                and headers.get("x-nessa-endpoint-process-id") == pid
                and headers.get("x-nessa-runtime-instance"))


def health(runtime, fingerprint, plist, service):
    response = request("/health", 0.25)
    observed_at = dt.datetime.now(dt.timezone.utc)
    if response is None or response[0] != 200:
        return None
    try:
        definition = plistlib.loads(plist.read_bytes())
    except (OSError, ValueError, plistlib.InvalidFileException):
        return None
    env = definition.get("EnvironmentVariables", {})
    if (definition.get("ProgramArguments") != [str(runtime / "nessa"), "server",
                                                "--desktop-runtime", str(runtime)]
            or env.get("NESSA_STAGE") != "ci" or env.get("NESSA_PORT") != "7420"
            or env.get("NESSA_RUNTIME_FINGERPRINT") != fingerprint):
        return None
    state = command("/bin/launchctl", "print", service)
    pid = re.search(r"(?m)^\s*pid = (\d+)\s*$", state.stdout) if not state.returncode else None
    generation = env.get("NESSA_SERVICE_GENERATION", "")
    if pid and matched(response[1], fingerprint, generation, pid[1]):
        return observed_at, (generation, pid[1], response[1]["x-nessa-runtime-instance"])
    return None


def timestamp(line):
    return dt.datetime.fromisoformat(line.split()[0].replace("Z", "+00:00"))


def startup_marks(path):
    marks = {}
    duplicate = set()
    if not path.is_file():
        return marks
    for line in path.read_text(errors="replace").splitlines():
        if "nessa.timing:" not in line:
            continue
        mark = re.search(r'\bmark="?(window_shown|gateway_ready|stage_enter|stage_published)"?\b', line)
        ticks = re.search(r"\bsince_process_start_ms=(\d+)\b", line)
        if mark and ticks:
            key = mark[1]
            if key in marks:
                duplicate.add(key)
            marks[key] = (int(ticks[1]), timestamp(line), line)
    return {key: value for key, value in marks.items() if key not in duplicate}


def inventory():
    response = request("/onboarding/agents", 3)
    at = dt.datetime.now(dt.timezone.utc)
    if response is None or response[0] != 200:
        return None
    try:
        agents = json.loads(response[2])["agents"]
        allowed = {"ready", "not-configured", "not-installed", "needs-authentication"}
        ids = {agent["id"] for agent in agents}
        states = [agent["readiness"] for agent in agents]
        if ids != {"claude", "codex", "opencode"} or len(states) != len(ids):
            return None
        return (at, states.count("ready")) if set(states) <= allowed else None
    except (KeyError, TypeError, ValueError):
        return None


def duration(after, before):
    return round((after - before).total_seconds() * 1000, 1)


def gateway_marks(path, health_at):
    started = []
    listening = []
    warmed = 0
    if path.is_file():
        for line in path.read_text(errors="replace").splitlines():
            if "nessa server listening" in line:
                listening.append(timestamp(line))
            if ("nessa_sdk::timing:" in line and "agent process started" in line
                    and (elapsed := re.search(r"\belapsed_ms=([0-9]+(?:\.[0-9]+)?)", line))):
                started.append((timestamp(line), float(elapsed[1])))
            if "runtime warmed off the request path" in line:
                warmed += 1
    return {
        "listener_mark_count": len(listening),
        "sdk_spawn_mark_count": len(started),
        "health_observation_to_first_sdk_spawn_success_wall_ms":
            duration(started[0][0], health_at) if len(listening) == 1 and started else None,
        "first_sdk_spawn_success_elapsed_ms":
            round(started[0][1], 1) if len(listening) == 1 and started else None,
        "warm_up_prepared_log_count": warmed,
        "provider_exec_os_event": "not_collected",
    }


def observe_window(observer):
    if observer is None:
        return {}
    try:
        out, _ = observer.communicate(timeout=15)
    except subprocess.TimeoutExpired:
        observer.kill()
        out, _ = observer.communicate()
    result = {"aqua_window_observation_complete": observer.returncode == 0}
    for key in ("aqua_window_epoch_ms", "aqua_welcome_epoch_ms"):
        match = re.search(rf"\b{key}=([0-9]+)\b", out)
        result[key] = int(match[1]) if match else None
    return result


def collect(app, observe_agents, aqua):
    home = Path.home()
    base = home / ".nessa"
    log = base / "ci/logs"
    label = "so.nessa.gateway.ci"
    service = f"gui/{os.getuid()}/{label}"
    plist = home / f"Library/LaunchAgents/{label}.plist"
    staging = home / f"Library/Application Support/Nessa/gateway-runtimes/{label}"
    guard(app, base, plist, staging, service)
    runtime = app / "Contents/Resources/runtime"
    fingerprint = json.loads((runtime / "manifest.json").read_text())["fingerprint"]
    if not re.fullmatch(r"[0-9a-f]{64}", fingerprint) or not (runtime / "nessa").is_file():
        raise SystemExit("Refused: invalid bundled runtime")
    if os.stat(runtime).st_dev != os.stat(home).st_dev:
        raise SystemExit("Refused: source and staging parent are not on the same device")
    observer = subprocess.Popen([str(aqua), "window", str(app)], stdout=subprocess.PIPE,
                                stderr=subprocess.DEVNULL, text=True) if aqua else None
    if command("/usr/bin/open", "-n", str(app)).returncode:
        if observer:
            observer.terminate()
            observer.wait(timeout=2)
        raise SystemExit("LaunchServices did not accept this app")
    deadline = time.monotonic() + 120
    first_health = found_agents = None
    future = None
    with concurrent.futures.ThreadPoolExecutor(max_workers=1) as worker:
        while time.monotonic() < deadline:
            marks = startup_marks(log / "host.log")
            first_health = first_health or health(runtime, fingerprint, plist, service)
            if observe_agents and first_health and not found_agents:
                if future and future.done():
                    found_agents = future.result()
                    future = None
                if not found_agents and future is None and "window_shown" in marks:
                    future = worker.submit(inventory)
            if (observe_agents and found_agents and first_health
                    and {"window_shown", "gateway_ready"} <= marks.keys()
                    and (staging / fingerprint).is_dir()):
                break
            time.sleep(0.1)
    marks = startup_marks(log / "host.log")
    native = observe_window(observer)
    if not first_health or not {"window_shown", "gateway_ready"} <= marks.keys():
        print(json.dumps({"launchservices_accepted": True,
                          "host_window_mark": "window_shown" in marks,
                          "host_ready_mark": "gateway_ready" in marks,
                          "health_identity_matched": bool(first_health),
                          "onboarding_http_observed": bool(found_agents), **native}))
        raise SystemExit("Incomplete: missing identity-matched health or unique first-launch markers")
    window, ready = marks["window_shown"], marks["gateway_ready"]
    if (not re.search(r'\blabel="?setup"?(?:\s|$)', window[2])
            or "app_translocated=true" in (log / "host.log").read_text(errors="replace")):
        raise SystemExit("Incomplete: first mark was not the expected bundled setup window")
    staging_enter, staging_published = marks.get("stage_enter"), marks.get("stage_published")
    last_health = health(runtime, fingerprint, plist, service)
    health_at, identity = first_health
    if not last_health or last_health[1] != identity:
        raise SystemExit("Incomplete: the exact bundle-backed service did not remain healthy")
    if aqua and native.get("aqua_window_observation_complete"):
        picker = subprocess.run([str(aqua), "picker", str(app)], capture_output=True, text=True,
                                timeout=30)
        press = re.search(r"\baqua_picker_after_press_ms=(-?[0-9]+)\b", picker.stdout)
        native["aqua_picker_after_press_ms"] = int(press[1]) if press else None
        native["aqua_picker_observation_complete"] = picker.returncode == 0 and press is not None
    native_window_ms = native.get("aqua_window_epoch_ms")
    if native_window_ms is not None:
        native["aqua_window_to_health_observation_wall_ms"] = duration(
            health_at, dt.datetime.fromtimestamp(native_window_ms / 1000, tz=dt.timezone.utc))
    print(json.dumps({
        "profile": "fresh-hosted-ci-adhoc-not-dmg",
        "window_show_to_host_ready_ms": ready[0] - window[0],
        "window_show_to_health_observation_wall_ms": duration(health_at, window[1]),
        "window_show_to_onboarding_http_observation_wall_ms":
            duration(found_agents[0], window[1]) if found_agents else None,
        "onboarding_http_ready_count": found_agents[1] if found_agents else None,
        "runtime_directory_present_at_end": (staging / fingerprint).is_dir(),
        "bundle_runtime_fingerprint": fingerprint,
        "gateway_pid": identity[1],
        "health_identity": "bundle_fingerprint_generation_pid_and_instance_verified",
        "host_ready_to_stage_entry_ms":
            staging_enter[0] - ready[0] if staging_enter else None,
        "stage_entry_to_publication_ms":
            staging_published[0] - staging_enter[0] if staging_enter and staging_published else None,
        **native,
    }, indent=2))
    if observe_agents and not found_agents:
        raise SystemExit("Incomplete: no well-formed onboarding inventory response")
    if aqua and not native.get("aqua_picker_observation_complete"):
        raise SystemExit("Incomplete: native welcome/picker observation did not finish")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--observe-agents", action="store_true")
    parser.add_argument("--aqua", type=Path)
    args = parser.parse_args()
    collect(args.bundle.expanduser().resolve(), args.observe_agents, args.aqua)
