"""Optional local gRPC integration test. Runs only with a temporary loopback server."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import secrets
import subprocess
import grpc


def field(tag, data):
    """Encode a short, length-delimited protobuf field for this synthetic test."""
    assert tag < 16 and len(data) < 128
    return bytes([8 * tag + 2, len(data)]) + data


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--dev-root", type=Path, default=(
        Path(os.environ["LOCALAPPDATA"]) / "SC Flight Companion" / "dev"))
    opts = parser.parse_args()
    secret = secrets.token_urlsafe(27)
    calls = []

    def authorize(ctx):
        if dict(ctx.invocation_metadata()).get("authorization") != "Bearer " + secret:
            ctx.abort(grpc.StatusCode.UNAUTHENTICATED, "invalid")

    discoveries = 0

    def actions(request, ctx):
        nonlocal discoveries
        authorize(ctx)
        discoveries += 1
        if discoveries == 1:
            return b""  # Loading screen can return an empty list.
        assert not request
        return b"".join(field(1, field(1, name)) for name in
                        (b"v_lights_on", b"v_atc_request", b"v_deploy_landing_system"))

    def stream(request, ctx):
        authorize(ctx)
        assert not request
        gear = field(8, field(1, b"\x10\x01"))
        vehicle = field(3, field(2, field(2, b"Fixture") + b"\x20\x01" + gear))
        weapons = field(4, field(5, b"\x08\x01\x10\x30"))
        pilot = field(6, field(2, b"\x08\x03\x10\x01"))
        playing = field(9, b"\x08\x03")
        yield vehicle + weapons + pilot + playing
        yield field(6, field(2, b"\x08\x01")) + playing

    def trigger(request, ctx):
        authorize(ctx)
        calls.append(request)
        return b"\x08\x01"

    server = grpc.server(ThreadPoolExecutor(max_workers=4))
    methods = {
        "ListTriggerableActions": grpc.unary_unary_rpc_method_handler(actions),
        "TelemetryStream": grpc.unary_stream_rpc_method_handler(stream),
        "TriggerGameAction": grpc.unary_unary_rpc_method_handler(trigger),
    }
    server.add_generic_rpc_handlers((grpc.method_handlers_generic_handler(
        "sc.game.telemetry.v1.GameTelemetryService", methods),))
    port = server.add_insecure_port("127.0.0.1:0")
    assert port > 1024 and port != 2942
    server.start()
    try:
        dev = opts.dev_root
        env = dict(os.environ, SCFC_STUB_PORT=str(port), SCFC_STUB_TOKEN=secret,
                   CARGO_TARGET_DIR=str(dev / "target"))
        if (dev / "cargo/bin/cargo.exe").exists():
            env.update(CARGO_HOME=str(dev / "cargo"), RUSTUP_HOME=str(dev / "rustup"))
            env["PATH"] = str(dev / "cargo/bin") + os.pathsep + env["PATH"]
        gcc = Path(os.environ["LOCALAPPDATA"]) / "SCFCtoolchain/mingw64/bin"
        if (gcc / "gcc.exe").exists():
            env["PATH"] = str(gcc) + os.pathsep + env["PATH"]
            env["CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER"] = str(gcc / "gcc.exe")
        protoc = dev / "protoc/protoc/data/bin/protoc.exe"
        if protoc.exists():
            env["PROTOC"] = str(protoc)
        manifest = dev / "desktop/src-tauri/Cargo.toml"
        subprocess.run(["cargo", "test", "--locked", "--manifest-path", str(manifest),
                        "grpc_stub", "--", "--ignored"], env=env, check=True, timeout=300)
        assert discoveries == 2
        assert calls == [field(1, name) for name in
                         (b"v_lights_on", b"v_atc_request", b"v_deploy_landing_system")]
    finally:
        server.stop(grace=None)


if __name__ == "__main__":
    main()
