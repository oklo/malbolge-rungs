#!/usr/bin/env python3
"""build_ps.py — assembler/measure for the STRIDE-S park106 layout (rotate-1).

Stride-S walk: CRZs at b+K0, b+K0+S, ..., b+K0+(k-1)S with S-1 NOPs between.
Residue classes (K0+b)%S are independent (validated vs brute force).
Data pins identical to park106; only code_ops gains the NOP interleave.

Sweep winners (dpk_s2, real p106 specs):
  k=5 K0=3 S=2 -> 68/256 (bound np106/idl = 69)
  k=5 K0=1 S=3 -> 65   k=5 K0=5 S=3 -> 66   k=7 K0=8/4/1 S=2 -> 64
"""
import os, sys, subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "xor-1-push"))
import mal

OPS = mal.VALID_CODES
PROLOGUE = [23, 40, 40, 40, 62, 62, 40, 40, 40]
DATA106 = {40: 122, 123: 105, 86: 106, 106: 121, 107: 121, 108: 85}
DATA71 = {40: 122, 123: 70, 71: 121, 72: 121, 73: 61, 62: 71}
PARKS = {106: (DATA106, {106, 107}), 71: (DATA71, {71, 72})}


def code_ops(k, k0, S):
    walk = [62]
    for _ in range(k - 1):
        walk += [68] * (S - 1) + [62]
    return PROLOGUE + [68] * (k0 - 1) + walk + [5, 81]


def valid_bytes(a):
    return [v for v in range(33, 127) if mal.code_of(v, a) in OPS]


def spec_lines(k, k0, S, L, park):
    data, xcells = PARKS[park]
    ops = code_ops(k, k0, S)
    if len(ops) > 40:
        raise ValueError(len(ops))
    prog = [None] * L
    for a, op in enumerate(ops):
        b = mal.byte_for(op, a)
        if b is None:
            raise ValueError((a, op))
        prog[a] = b
    for a, v in data.items():
        if a < len(ops) or a >= L:
            raise ValueError((k, k0, S, a))
        prog[a] = v
    out = []
    for a in range(L):
        if a < len(ops):
            out.append(f"{a} X {mal.XLAT2[prog[a]-33]}")
        elif a in xcells:
            out.append(f"{a} X {data[a]}")
        elif a in data:
            out.append(f"{a} F {data[a]}")
        else:
            out.append(f"{a} E")
    return "\n".join(out) + "\n", prog, ops


def solve(k, k0, S, L, emit=False, park=106):
    spec, prog, ops = spec_lines(k, k0, S, L, park)
    sp = os.path.join(HERE, f"spec_psbuild_k{k}_o{k0}_s{S}_L{L}_p{park}.txt")
    with open(sp, "w") as fh:
        fh.write(spec)
    cmd = [os.path.join(HERE, ".", "dpk_s2"), sp, str(k), str(L), str(k0), "0", str(S)] + (
        ["emit"] if emit else [])
    r = subprocess.run(cmd, capture_output=True, text=True)
    score = int(r.stderr.strip().split("best=")[-1].split("/")[0])
    os.unlink(sp)
    return score, r.stdout, prog, ops


def assemble(k, k0, S, L, park=106):
    data, xcells = PARKS[park]
    score, stdout, prog, ops = solve(k, k0, S, L, emit=True, park=park)
    chosen = {}
    for line in stdout.strip().splitlines():
        a, v = line.split()
        chosen[int(a)] = int(v)
    P = len(ops)
    for a in range(L):
        if a < P or a in data:
            continue
        v = chosen.get(a)
        if v is None or v not in valid_bytes(a):
            v = valid_bytes(a)[0]
        prog[a] = v
    for a in range(L):
        if prog[a] is None:
            prog[a] = valid_bytes(a)[0]
        assert mal.code_of(prog[a], a) in OPS, (a, prog[a])
    return score, bytes(prog)


def measure(progbytes):
    ok = []
    for b in range(256):
        out, st, _ = mal.run(list(progbytes), [b])
        if st == "Halted" and out == bytes([((b << 1) | (b >> 7)) & 0xFF]):
            ok.append(b)
    return ok


if __name__ == "__main__":
    if sys.argv[1] == "one":
        k, k0, S, L = int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), int(sys.argv[5])
        park = int(sys.argv[6]) if len(sys.argv) > 6 else 106
        score, pb = assemble(k, k0, S, L, park)
        path = os.path.join(HERE, f"cand_p{park}_k{k}_o{k0}_s{S}_L{L}.mal")
        open(path, "wb").write(pb)
        ok = measure(pb)
        print(f"park={park} k={k} K0={k0} S={S} L={L} dp={score}/256 model={len(ok)}/256 -> {path}", flush=True)
        open(os.path.join(HERE, f"covered_p{park}_k{k}_o{k0}_s{S}_L{L}.txt"), "w").write(repr(ok) + "\n")
    elif sys.argv[1] == "score":
        k, k0, S, L = int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), int(sys.argv[5])
        park = int(sys.argv[6]) if len(sys.argv) > 6 else 106
        s, _, _, _ = solve(k, k0, S, L, park=park)
        print(f"park={park} k={k} K0={k0} S={S} L={L} dp={s}/256")
