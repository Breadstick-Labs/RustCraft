"""Loopback-only smoke tests. No LAN address or game build is required."""
from argparse import ArgumentTypeError
from http.client import HTTPConnection
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from urllib.parse import urlsplit

SCRIPT = Path(__file__).with_name("lan-browser.py")
LAN = runpy.run_path(str(SCRIPT))


class Launcher(unittest.TestCase):
    def test_only_literal_private_endpoints(self):
        endpoint = LAN["endpoint"]
        self.assertEqual(endpoint("10.1.2.3"), "ws://10.1.2.3:45211")
        self.assertEqual(endpoint("ws://172.16.1.2:80/"), "ws://172.16.1.2:80")
        for value in (
            "127.0.0.1", "0.0.0.0", "172.15.1.2", "172.32.0.1", "192.169.1.1",
            "hostname.local", "10.0.0.1.evil", "10.1.2.3:0", "10.0.0.1:65536",
            "wss://10.1.2.3", "user@10.0.0.1", "10.0.0.1:123/?invite=secret",
            "10.0.0.1#fragment", "10.1.2.3:80; script-src *", "10.1.2.3:80\r\nHost:x",
        ):
            with self.subTest(value=value), self.assertRaises(ArgumentTypeError):
                endpoint(value)

    def test_serves_only_the_game_on_loopback(self):
        with TemporaryDirectory() as folder:
            bundle = Path(folder)
            snippets = bundle / "snippets/rustcraft-native-test/src/web"
            snippets.mkdir(parents=True)
            for file in (bundle / "rustcraft.js", bundle / "rustcraft_bg.wasm",
                         snippets / "platform.js", snippets / "touch.js", snippets / "benchmark.js",
                         snippets / "terrain.js"):
                file.write_bytes(b"engine")
            (bundle / "join-code").write_bytes(b"private")
            (snippets / "extra.js").write_bytes(b"private")
            proc = subprocess.Popen(
                [sys.executable, str(SCRIPT), "192.168.1.25", "--engine", folder, "--port", "0"],
                stdout=subprocess.PIPE, text=True,
            )
            try:
                url = urlsplit(proc.stdout.readline().split()[1])
                self.assertEqual(url.hostname, "127.0.0.1")

                def request(path, headers=None):
                    conn = HTTPConnection(url.hostname, url.port, timeout=4)
                    try:
                        conn.request("GET", path, headers=headers or {})
                        response = conn.getresponse()
                        return response.status, response.headers, response.read()
                    finally:
                        conn.close()

                status, headers, html = request(url.path)
                self.assertEqual(status, 200)
                self.assertIn(b'content="ws://192.168.1.25:45211"', html)
                self.assertIn(b'href="https://rustcraft.breadsticklabs.com/#download"', html)
                policy = headers["Content-Security-Policy"]
                self.assertIn("ws://192.168.1.25:45211", policy)
                self.assertNotIn("ws:", policy.split())
                self.assertIn("frame-ancestors 'none'", policy)
                self.assertEqual(request(url.path, {"Host": "other.example"})[0], 403)
                for path in ("join-code", "../join-code", "%2e%2e/join-code",
                             "snippets/rustcraft-native-test/src/web/extra.js"):
                    self.assertEqual(request("/play/engine/" + path)[0], 404)
                for name in ("benchmark.js", "terrain.js"):
                    status, headers, body = request("/play/engine/snippets/rustcraft-native-test/src/web/" + name)
                    self.assertEqual((status, headers["Content-Type"], body), (200, "text/javascript", b"engine"))
                status, headers, body = request("/play/engine/rustcraft_bg.wasm")
                self.assertEqual((status, headers["Content-Type"], body),
                                 (200, "application/wasm", b"engine"))
            finally:
                proc.terminate()
                proc.wait(timeout=5)
                proc.stdout.close()


if __name__ == "__main__":
    unittest.main()
