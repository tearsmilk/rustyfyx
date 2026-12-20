"""Build and package the standalone Intel Mac client. Run with Python 3.9+."""
import hashlib
import json
import os
from pathlib import Path
import plistlib
import shutil
import struct
import subprocess
import sys
import tempfile
import zipfile
import zlib

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-apple-darwin"
MINIMUM = "11.0"


def check_binary(path):
    """Fail packaging if Cargo reused a binary for a newer OS or another CPU."""
    with path.open("rb") as f:
        magic, cpu, _, kind, count, *_ = struct.unpack("<8I", f.read(32))
        if (magic, cpu, kind) != (0xfeedfacf, 0x01000007, 2):
            raise ValueError("Expected an Intel x86_64 Mach-O executable")
        for _ in range(count):
            cmd, size = struct.unpack("<II", f.read(8))
            payload = f.read(size - 8)
            if cmd == 0x32:  # LC_BUILD_VERSION
                platform, minimum = struct.unpack_from("<II", payload)
                if (platform, minimum) != (1, 11 << 16):
                    raise ValueError("Expected macOS deployment target 11.0")
                return
    raise ValueError("Missing LC_BUILD_VERSION")


def check_adhoc(contents, exe):
    """Check rcodesign's ad hoc CodeDirectory and bundle seals without a CMS identity."""
    data = exe.read_bytes()
    offset = 32
    for _ in range(struct.unpack_from("<I", data, 16)[0]):
        command, size = struct.unpack_from("<II", data, offset)
        if command == 0x1d:  # LC_CODE_SIGNATURE
            start, length = struct.unpack_from("<II", data, offset + 8)
            break
        offset += size
    else:
        raise ValueError("Missing embedded signature")
    signature = data[start:start+length]
    magic, length, count = struct.unpack_from(">3I", signature)
    if magic != 0xfade0cc0 or length > len(signature):
        raise ValueError("Invalid signature container")
    slots = {}
    for i in range(count):
        slot, pos = struct.unpack_from(">2I", signature, 12 + i*8)
        size = struct.unpack_from(">I", signature, pos+4)[0]
        slots[slot] = signature[pos:pos+size]
    directory = slots[0]
    magic, _, _, flags, hashes, _, special, pages, limit = struct.unpack_from(">9I", directory)
    digest_size, kind, _, shift = struct.unpack_from("4B", directory, 36)
    if magic != 0xfade0c02 or not flags & 2 or (digest_size, kind) != (32, 2):
        raise ValueError("Expected an ad hoc SHA-256 CodeDirectory")
    step = 1 << shift
    if limit != start or pages != (limit+step-1)//step or special < 3:
        raise ValueError("Unexpected signed region")

    def verify(index, payload):
        at = hashes + index*digest_size
        if directory[at:at+digest_size] != hashlib.sha256(payload).digest():
            raise ValueError(f"CodeDirectory mismatch at slot {index}")

    for i in range(pages):
        verify(i, data[i*step:min((i+1)*step, limit)])
    verify(-1, (contents / "Info.plist").read_bytes())
    verify(-2, slots[2])
    resources = (contents / "_CodeSignature" / "CodeResources").read_bytes()
    verify(-3, resources)
    seals = plistlib.loads(resources)["files2"]
    for path in (contents / "Resources").iterdir():
        entry = seals[path.relative_to(contents).as_posix()]
        if entry["hash2"] != hashlib.sha256(path.read_bytes()).digest():
            raise ValueError(f"Bundle seal mismatch for {path.name}")
    print(f"Verified {pages} pages, bundle metadata and {len(seals)} sealed resources")


def app_icon():
    """A pixel-art blossom on a floating island, in standard ICNS PNG sizes."""
    tree = [
        "       aaaa     ",
        "     aabbccaa   ",
        "   aabbccccbba  ",
        "  abbcccccccbba ",
        " abbbccbccbbbaa ",
        " abcbbaabbbbaaa ",
        " aabaaaadaada   ",
        "   a d  d d     ",
        "      dddd      ",
        "       de       ",
        "    gggdeggg    ",
        "  gggggdeggggg  ",
        "gggggggfffffgggg",
        "gggggggggggggggg",
        "llggggggggggggkk",
        "llmmllggggkkjjkk",
        "  mmllmmkkjjkk  ",
        "    llmmkkjj    ",
        "      mmkk      ",
    ]
    palette = dict(zip("abcdefglmkj", (
        "B34D71", "F283A1", "FFC1C8", "512F37", "94503C", "467A49",
        "96CB58", "A76440", "C7864B", "703D34", "89513C")))
    colors = {key: bytes.fromhex(value + "ff") for key, value in palette.items()}

    def px(x, y):
        if max(abs(x - 15.5)-8, 0)**2 + max(abs(y - 15.5)-8, 0)**2 > 42:
            return bytes(4)
        if 6 <= x < 26 and 4 <= y < 28:
            c = tree[(y-4)*len(tree)//24][(x-6)*16//20]
            if c in colors:
                return colors[c]
        return bytes((24+y, 47+y, 75+y, 255))

    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name+data))

    body = bytearray()
    for tag, size in [(b"icp4", 16), (b"icp5", 32), (b"icp6", 64),
                      (b"ic07", 128), (b"ic08", 256), (b"ic09", 512), (b"ic10", 1024)]:
        rows = [b"\0" + b"".join(px(x*32//size, y) for x in range(size)) for y in range(32)]
        raw = b"".join(rows[y*32//size] for y in range(size))
        png = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
               + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))
        body += tag + struct.pack(">I", len(png)+8) + png
    return b"icns" + struct.pack(">I", len(body)+8) + body


def notices(packages):
    lines = []
    for dep in sorted(packages, key=lambda x: x["name"]):
        if not dep["source"]:
            continue
        lines.append(f'{dep["name"]} {dep["version"]}    {dep["license"]}')
        lines.append(dep["repository"] or "")
        for path in sorted(Path(dep["manifest_path"]).parent.iterdir()):
            if path.name.upper().startswith(("LICENSE", "LICENCE", "NOTICE")) and path.is_file():
                lines.append(path.read_text(encoding="utf-8", errors="replace"))
    return "\n".join(lines)


def main():
    os.chdir(ROOT)
    os.environ["MACOSX_DEPLOYMENT_TARGET"] = MINIMUM
    subprocess.run(["cargo", "build", "--release", "--locked", "--target", TARGET,
                    "-p", "rustyfyx"], check=True)
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET]))
    out = Path(meta["target_directory"])
    binary = out / TARGET / "release" / "rustyfyx"
    check_binary(binary)
    archive = out / "Rustyfyx-macOS-11-Intel.zip"
    version = next(p["version"] for p in meta["packages"] if p["name"] == "rustyfyx")
    with tempfile.TemporaryDirectory(dir=out) as directory:
        root = Path(directory)
        app = root / "Rustyfyx.app"
        contents = app / "Contents"
        resources = contents / "Resources"
        exe = contents / "MacOS" / "rustyfyx"
        exe.parent.mkdir(parents=True)
        resources.mkdir()
        shutil.copyfile(binary, exe)
        exe.chmod(0o755)
        (resources / "Rustyfyx.icns").write_bytes(app_icon())
        (resources / "ThirdParty.txt").write_text(notices(meta["packages"]), encoding="utf-8")
        (contents / "Info.plist").write_bytes(plistlib.dumps(dict(
            CFBundleIdentifier="io.github.tearsmilk.rustyfyx",
            CFBundleExecutable=exe.name, CFBundleName="Rustyfyx", CFBundleDisplayName="Rustyfyx",
            CFBundlePackageType="APPL", CFBundleInfoDictionaryVersion="6.0",
            CFBundleShortVersionString=version, CFBundleVersion=version,
            CFBundleIconFile="Rustyfyx.icns", NSHighResolutionCapable=True,
            LSMinimumSystemVersion=MINIMUM, NSPrincipalClass="NSApplication",
            NSSupportsAutomaticGraphicsSwitching=True,
        )))
        if sys.platform == "darwin":
            subprocess.run(["codesign", "--force", "--sign", "-", app], check=True)
            subprocess.run(["codesign", "--verify", "--strict", app], check=True)
        else:
            subprocess.run(["rcodesign", "sign", "--timestamp-url", "none", app], check=True)
            check_adhoc(contents, exe)
        check_binary(exe)
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
            for path in sorted(app.rglob("*")):
                if path.is_file():
                    z.write(path, path.relative_to(root))
            z.write(ROOT / "tools" / "macos.txt", "README.txt")
    print(archive)


if __name__ == "__main__":
    main()
