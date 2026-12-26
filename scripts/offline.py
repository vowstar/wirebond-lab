"""Package a release for both cached HTTPS use and standalone file use."""
import base64
import hashlib
import html
import json
import os
from pathlib import Path
import re

root = Path(__file__).resolve().parents[1]
out = Path(os.environ["TRUNK_STAGING_DIR"])
if os.getenv("TRUNK_PROFILE") == "debug":
    raise SystemExit(0)

index = out / "index.html"
js, = out.glob("wirebond-gui*.js")
wasm, = out.glob("wirebond-gui*.wasm")
icon = out / "favicon.svg"
files = [index, js, wasm, icon]
worker = (root / "web/worker.js").read_text()
version = hashlib.sha256(worker.encode())
for asset in files:
    version.update(asset.read_bytes())
worker = worker.replace("VERSION", json.dumps(version.hexdigest()))
worker = worker.replace("FILES", json.dumps([f.name for f in files]))
(out / "sw.js").write_text(worker)

# Inline bindings, module and icon for browsers that block fetch from file URLs.
page = re.sub(r'<link rel="(?:module)?preload"[^>]*>', "", index.read_text())
for asset, mime in [(js, "text/javascript"), (wasm, "application/wasm"), (icon, "image/svg+xml")]:
    url = ("./" if asset != icon else "") + asset.name
    if url not in page:
        raise ValueError(f"Unexpected Trunk asset path for {asset.name}. Use --public-url ./")
    page = page.replace(url, "data:" + mime + ";base64," + base64.b64encode(asset.read_bytes()).decode())
licenses = [root/"LICENSE-MIT", root/"LICENSE-APACHE", *sorted((out/"LICENSES").iterdir())]
notes = "\n\n".join(f.name + "\n" + f.read_text() for f in licenses)
page = page.replace("</body>", '<pre hidden id="licenses">' + html.escape(notes) + "</pre></body>")
(out / "WireBondLab.html").write_text(page)
