"""Reconstruct the 1,016-byte XOR program and verify with the board's Rust VM.

Run from a malbolge-rungs checkout after cargo build --release --locked.
Only the selected schedule is needed. No random optimization is repeated.
"""
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
OLD = ROOT / "research/astra-xor1024-compact-2026-09-06"
WINNER = ROOT / "solutions/xor-1-len1024/gpt-6-codex.mal"
VM = ROOT / "target/release/malbolge-rungs"
RUNG = "L2.X1024.xor-1-len1024"
DIGEST = "223d34e42b8ca52d6e4d1d86b39c85a9248dfc5fa1650696904a293bfa637275"
OPS = (4, 5, 23, 39, 40, 62, 68, 81)
MASKS = (3, 128, 162, 403, 18, 548, 6)
# Only free locations of the published compact router change.
CHANGES = {34: 34, 46: 88, 48: 108, 50: 67, 51: 83, 52: 82,
           64: 111, 66: 90, 69: 64, 70: 64}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def router():
    raw = bytearray((OLD / "base.mal").read_bytes())
    assert sha(raw) == "67fa7df6f76a9f1a3f0dffe951bcef51fc18c15d70ee38e8b4bd75994b601f6b"
    post = [list(map(int, s.split())) for s in (OLD / "router-input.txt").read_text().splitlines()]
    for i, value in CHANGES.items():
        assert post[i][2] and 33 <= value <= 126 and (i + value) % 94 in OPS
        raw[i] = value
    # Free slots in router-input.txt are placeholders. Use the physical bytes.
    for i, row in enumerate(post):
        if row[2]:
            row[1] = raw[i]

    def returns(v):
        # The first MOVD follows the sixth byte. Eight more seek the root.
        d = v + 1
        for _ in range(8):
            if not 34 <= d <= 127 or not 33 <= post[d][1] <= 126:
                return False
            d = post[d][1] + 1
        return d == 41

    usable = {v for v in range(33, 127) if returns(v)}
    assert len(usable) == 73
    masks = [sum(1 << j for j, op in enumerate(OPS)
                 if 33 + (op - i - 33) % 94 in usable) for i in range(94)]
    assert min(x.bit_count() for x in masks) == 4
    return raw, masks


def reconstruct(directory):
    raw, masks = router()
    (directory / "base.mal").write_bytes(raw)
    (directory / "allowed.txt").write_text("".join(f"{m}\n" for m in masks))
    (directory / "config.txt").write_text("0 134 11 " + "40 " * 9 + "68 40\n")
    exe = directory / "optimize"
    dst = directory / "answer.mal"
    subprocess.run(["cc", "-O3", OLD / "biased243_model.c", "-o", exe], check=True)
    result = json.loads(subprocess.check_output([
        exe, "0", "244", directory / "allowed.txt", ",".join(map(str, MASKS)),
        "-", directory / "base.mal", dst, directory / "config.txt"
    ]))
    assert result["upper_score"] == 256
    source = dst.read_bytes()
    assert len(source) == 1016 and sha(source) == DIGEST
    assert source == WINNER.read_bytes()
    assert all(33 <= x <= 126 and (x + i) % 94 in OPS for i, x in enumerate(source))
    return dst


def verify(source):
    result = json.loads(subprocess.check_output([
        VM, "verify", "--rung", RUNG, "--program", source, "--epochs", "256", "--json"
    ]))
    row, = result["results"]
    epochs = row["outcome"]["epochs"]
    assert result["all_passed"] and len(epochs) == 256 and row["program_sha256"] == DIGEST
    for b, epoch in enumerate(epochs):
        case, = epoch["cases"]
        assert epoch["passed"] and int(case["input_hex"][:2], 16) == b
        assert case["status"] == "Halted" and case["observed_hex"] == f"{b ^ 0x51:02x}"
        single = json.loads(subprocess.check_output([
            VM, "execute", "--program", source, "--input-hex", f"{b:02x}"
        ]))
        assert single["backend_kind"] == "Native" and single["output"] == [b ^ 0x51]
        assert single["status"] == "Halted" and single["steps"] == 170
    print(json.dumps(dict(program_sha256=DIGEST, source_bytes=1016, official_passes=256,
                          single_byte_passes=256, steps_per_single_byte=170)))


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Use Python without -O so that all checks run.")
    with tempfile.TemporaryDirectory() as work:
        verify(reconstruct(Path(work)))

