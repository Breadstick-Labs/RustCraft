#!/usr/bin/env python3
"""Run the WebGPU client on loopback for a direct, unencrypted LAN game."""
import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from ipaddress import IPv4Address, IPv4Network
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PUBLIC = ROOT / "site" / "public"
PRIVATE = tuple(IPv4Network(net) for net in ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"))
TYPES = {
    ".html": "text/html; charset=utf-8", ".js": "text/javascript",
    ".css": "text/css", ".wasm": "application/wasm", ".svg": "image/svg+xml",
    ".webp": "image/webp", ".mp3": "audio/mpeg",
}


def endpoint(value):
    """Accept a literal private address only. Never put an invite in the URL."""
    address, sep, port = value.removeprefix("ws://").removesuffix("/").partition(":")
    try:
        ip = IPv4Address(address)
        if sep and not (port.isascii() and port.isdecimal()):
            raise ValueError
        port = int(port) if sep else 45211
        if any(ip in net for net in PRIVATE) and 1 <= port <= 65535:
            return f"ws://{ip}:{port}"
    except ValueError:
        pass
    raise argparse.ArgumentTypeError("Use a private IPv4 address such as 192.168.1.25:45211")


def assets(engine, server):
    # Serve a fixed map. Requests never become filesystem paths.
    files = {}
    for name in ("play/game.css", "play/launch.js", "wordmark.svg", "copper-lake.mp3", "copper-lake.webp"):
        files["/" + name] = (PUBLIC / name).read_bytes()
    # The published website installs an optional font through npm.
    files["/play/game.css"] = b"".join(
        line for line in files["/play/game.css"].splitlines(True) if not line.startswith(b"@font-face")
    )
    html = (PUBLIC / "play/index.html").read_text(encoding="utf-8")
    page = html.replace("{{metadata}}", f'<title>RustCraft LAN</title><meta name="rustcraft-lan" content="{server}">')
    # The local launcher has no download page of its own.
    page = page.replace('href="/#download"', 'href="https://rustcraft.breadsticklabs.com/#download"')
    files["/play/"] = files["/"] = page.encode()
    paths = [engine / "rustcraft.js", engine / "rustcraft_bg.wasm"]
    for name in ("platform.js", "storage.js", "touch.js", "benchmark.js", "terrain.js"):
        matches = list(engine.glob(f"snippets/rustcraft-native-*/src/web/{name}"))
        if len(matches) != 1:
            raise ValueError(f"Expected one {name} snippet in {engine}")
        paths.extend(matches)
    for path in paths:
        if not path.resolve().is_relative_to(engine.resolve()):
            raise ValueError("Game scripts must stay inside the bundle")
        files["/play/engine/" + path.relative_to(engine).as_posix()] = path.read_bytes()
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=endpoint, help="Private server IPv4[:port], default port 45211")
    parser.add_argument("--engine", type=Path, default=ROOT / "target/web", help="Extracted web engine directory")
    parser.add_argument("--port", type=int, default=8794, help="Local HTTP port (default 8794)")
    args = parser.parse_args()
    try:
        files = assets(args.engine, args.server)
    except (OSError, ValueError) as error:
        parser.error(f"{error}. Use --engine with the extracted RustCraft-web folder.")
    policy = (
        "default-src 'none'; style-src 'self'; img-src 'self'; media-src 'self' blob:; "
        "script-src 'self' 'wasm-unsafe-eval'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; "
        f"connect-src 'self' wss: ws://127.0.0.1:* ws://localhost:* {args.server}"
    )

    class Client(BaseHTTPRequestHandler):
        def do_GET(self):
            port = self.server.server_port
            expected = "127.0.0.1" if port == 80 else f"127.0.0.1:{port}"
            if self.headers.get_all("Host") != [expected]:
                return self.send_error(403)
            data = files.get(self.path)
            if data is None:
                return self.send_error(404)
            self.send_response(200)
            self.send_header("Content-Type", TYPES.get(Path(self.path).suffix, TYPES[".html"]))
            self.send_header("Content-Length", str(len(data)))
            self.send_header("Content-Security-Policy", policy)
            self.send_header("X-Content-Type-Options", "nosniff")
            self.send_header("Referrer-Policy", "no-referrer")
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(data)

        def log_message(self, *_):
            pass

    try:
        with ThreadingHTTPServer(("127.0.0.1", args.port), Client) as http:
            print(f"Open http://127.0.0.1:{http.server_port}/play/ and choose Join game.", flush=True)
            print(f"{args.server} is unencrypted. Use only on a trusted LAN. Ctrl+C stops the local page.", flush=True)
            http.serve_forever()
    except KeyboardInterrupt:
        pass
    except (OSError, OverflowError) as error:
        parser.error(f"{error}. Try a different --port.")


if __name__ == "__main__":
    main()
