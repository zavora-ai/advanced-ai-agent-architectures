"""Loopback operator surface. Run cargo build --locked before starting this server."""
import argparse
from html import escape
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
from pathlib import Path
import secrets
import subprocess
import tempfile
from urllib.parse import parse_qs, urlsplit
import os

ROOT = Path(__file__).resolve().parent
DRAWING = json.loads((ROOT / "fixtures/dock-form.json").read_text())
target = Path(os.getenv("CARGO_TARGET_DIR", ROOT / "target"))
BINARY = target / "debug" / ("autonomous-desk.exe" if os.name == "nt" else "autonomous-desk")


def backend(directory, *args):
    result = subprocess.run([str(BINARY), "web", str(directory), *map(str, args)],
                            capture_output=True, text=True)
    if result.returncode:
        raise ValueError(result.stderr.strip())
    return json.loads(result.stdout)


def button(action, label, version, fields=""):
    return (f'<form method="post" action="{action}"><input type="hidden" name="version" '
            f'value="{version}">{fields}<button>{escape(label)}</button></form>')


def draw_request(drawing, path, version):
    # This reader implements the three components used by this pinned drawing.
    nodes = {item["id"]: item for item in drawing["components"]}
    field, send = (nodes[node_id] for node_id in nodes["root"]["children"])
    action = next(a for a in drawing["actions"] if a["id"] == send["action"]["event"]["name"])
    if (field["component"], send["component"], action["tool"], action["args"]["dock"],
        field["value"]) != ("TextField", "Button", "request_purchase", {"path": "/dock"}, {"path": "/dock"}):
        raise ValueError("Unsupported drawing")
    entry = ('<label>' + escape(field["label"]) +
             ' <input name="dock" required pattern="north|south"></label> <small>north or south</small> ')
    return button(path + "/send", nodes[send["child"]]["text"], version, entry)


def handler(directory, operator_key):
    class Surface(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass  # The operator's loopback URL is a local credential.

        def respond(self, status, body):
            data = body.encode()
            self.send_response(status)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Referrer-Policy", "same-origin")
            self.send_header("Content-Security-Policy", "default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; frame-ancestors 'none'")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def page(self, path, message=""):
            data = backend(directory, "show")
            case = data["case"]
            role = "Operator desk" if path.startswith("/operator/") else "Purchasing request"
            rev = case["version"]
            price = f'{case["price_cents"] / 100:.2f}'
            form = ""
            if role == "Purchasing request" and case["state"] == "form":
                form = draw_request(DRAWING, path, rev)
            if role == "Operator desk" and case["state"] in {"held", "form"}:
                if case["state"] == "held":
                    form = button(path + "/allow", "Approve purchase", rev) + button(path + "/deny", "Deny purchase", rev)
                form += button(path + "/reprice", "Revise quoted price", rev,
                               '<label>New price in cents <input name="cents" type="number" min="1" required></label> ')
            return f"""<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>{role}</title><style>body{{font:18px system-ui;max-width:36rem;margin:4rem auto;padding:1rem}}button,input{{font:inherit}}form{{margin:1rem 0}}</style>
<main><h1>{role}</h1><p>{escape(message)}</p><p>Order {escape(case['work'])} · SEAL-6 · {escape(case['vendor'])} · USD {price}</p>
<p>State <strong>{escape(case['state'])}</strong> · revision {rev} · dock {escape(case['dock'] or 'unset')}</p>{form}
<p>Supplier effects: {data['supplier_effects']} · Receipt: {escape(case['receipt'] or 'pending')}</p>
<a href="{path}">Reload current revision</a></main></html>"""

        def role(self, path):
            if path == "/buyer":
                return "buyer"
            if secrets.compare_digest(path, "/operator/" + operator_key):
                return "operator"
            return None

        def do_GET(self):
            path = urlsplit(self.path).path
            if not self.role(path):
                return self.respond(404, "Unknown surface")
            self.respond(200, self.page(path))

        def do_POST(self):
            path, _, action = urlsplit(self.path).path.rpartition("/")
            role = self.role(path)
            host = "127.0.0.1:" + str(self.server.server_port)
            if self.headers.get("Host") != host or self.headers.get("Origin") != "http://" + host:
                return self.respond(403, "Submit from the local desk")
            allowed = {"buyer": {"send"}, "operator": {"deny", "allow", "reprice"}}
            if action not in allowed.get(role, set()):
                return self.respond(403, "This surface cannot issue that command")
            length = int(self.headers.get("Content-Length", "0"))
            if not 0 < length <= 1024:
                return self.respond(400, "Invalid form size")
            fields = parse_qs(self.rfile.read(length).decode())
            try:
                version = str(int(fields["version"][0]))
                if action == "send":
                    backend(directory, "send", version, fields["dock"][0])
                elif action == "reprice":
                    backend(directory, "reprice", version, fields["cents"][0])
                else:
                    backend(directory, "decide", version, action)
            except (ValueError, KeyError) as error:
                return self.respond(409, self.page(path, str(error)))
            self.send_response(303)
            self.send_header("Location", path)
            self.end_headers()
    return Surface


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=0, help="0 selects a free port")
    args = parser.parse_args()
    if not BINARY.is_file():
        raise SystemExit("First run cargo build --locked in companion/autonomous-desk")
    with tempfile.TemporaryDirectory() as directory:
        backend(directory, "init")
        key = secrets.token_urlsafe(24)
        with HTTPServer(("127.0.0.1", args.port), handler(directory, key)) as server:
            base = f"http://127.0.0.1:{server.server_port}"
            print(json.dumps({"buyer": base + "/buyer", "operator": base + "/operator/" + key}), flush=True)
            server.serve_forever()


if __name__ == "__main__":
    main()
