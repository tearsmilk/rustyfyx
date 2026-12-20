"""Build the web client using only files from the locked Cargo dependencies."""
import json
from pathlib import Path
import shutil
import subprocess

root = Path(__file__).resolve().parents[1]
target = "wasm32-unknown-unknown"
subprocess.run(["cargo", "build", "--release", "--locked", "--target", target,
                "-p", "rustyfyx"], cwd=root, check=True)
meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target],
    cwd=root))
dest = Path(meta["target_directory"]) / "web"
dest.mkdir(exist_ok=True)
for path in (root / "web").iterdir():
    if path.is_file():
        shutil.copy2(path, dest)
for package, script in [("miniquad", "gl.js"), ("sapp-jsutils", "sapp_jsutils.js")]:
    dep = next(p for p in meta["packages"] if p["name"] == package)
    source = Path(dep["manifest_path"]).parent
    shutil.copy2(source / "js" / script, dest)
    for path in source.glob("LICENSE*"):
        if path.is_file():
            shutil.copy2(path, dest / (package + "-" + path.name))
shutil.copy2(dest.parent / target / "release" / "rustyfyx.wasm", dest)
print(dest)
