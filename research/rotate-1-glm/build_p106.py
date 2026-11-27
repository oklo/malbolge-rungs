#!/usr/bin/env python3
"""build_p106.py — assembler/measure for the park106 layout (rotate-1 rung).

Park relocated 71/72 -> 106/107 (the only other loader-legal (121,121) pair);
return/route pins move 62/73 -> 86/108. DP scores (dpk_rot_s, J=0):
  k=7 K0=1 -> 63, k=5 K0=3 -> 63, k=7 K0=5 -> 63  (all real/buildable specs).

code_ops identical to the base family; only DATA pins differ.
"""
import os, sys, subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "xor-1-push"))
import mal

OPS = mal.VALID_CODES
PROLOGUE = [23, 40, 40, 40, 62, 62, 40, 40, 40]
DATA106 = {40: 122, 123: 105, 86: 106, 106: 121, 107: 121, 108: 85}
XCELLS = {106, 107}


def code_ops(k, k0):
    return PROLOGUE + [68] * (k0 - 1) + [62] * k + [5, 81]


def valid_bytes(a):
    return [v for v in range(33, 127) if mal.code_of(v, a) in OPS]


def spec_lines(k, k0, L):
    ops = code_ops(k, k0)
    if len(ops) > 40:
        raise ValueError(len(ops))
    prog = [None] * L
    for a, op in enumerate(ops):
        b = mal.byte_for(op, a)
        if b is None:
            raise ValueError((a, op))
        prog[a] = b
    for a, v in DATA106.items():
        if a < len(ops) or a >= L:
            raise ValueError((k, k0, a))
        prog[a] = v
    out = []
    for a in range(L):
        if a < len(ops):
            out.append(f"{a} X {mal.XLAT2[prog[a]-33]}")
        elif a in XCELLS:
            out.append(f"{a} X {DATA106[a]}")
        elif a in DATA106:
            out.append(f"{a} F {DATA106[a]}")
        else:
            out.append(f"{a} E")
    return "\n".join(out) + "\n", prog, ops


def solve(k, k0, L, emit=False):
    spec, prog, ops = spec_lines(k, k0, L)
    sp = os.path.join(HERE, f"spec_p106build_k{k}_o{k0}_L{L}.txt")
    with open(sp, "w") as fh:
        fh.write(spec)
    cmd = [os.path.join(HERE, ".", "dpk_rot_s"), sp, str(k), str(L), str(k0), "0"] + (
        ["emit"] if emit else [])
    r = subprocess.run(cmd, capture_output=True, text=True)
    score = int(r.stderr.strip().split("best=")[1].split("/")[0])
    os.unlink(sp)
    return score, r.stdout, prog, ops


def assemble(k, k0, L):
    score, stdout, prog, ops = solve(k, k0, L, emit=True)
    chosen = {}
    for line in stdout.strip().splitlines():
        a, v = line.split()
        chosen[int(a)] = int(v)
    P = len(ops)
    for a in range(L):
        if a < P or a in DATA106:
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
        k, k0, L = int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4])
        score, pb = assemble(k, k0, L)
        path = os.path.join(HERE, f"cand_p106_k{k}_o{k0}_L{L}.mal")
        open(path, "wb").write(pb)
        ok = measure(pb)
        print(f"k={k} K0={k0} L={L} dp={score}/256 model={len(ok)}/256 -> {path}", flush=True)
        open(os.path.join(HERE, f"covered_p106_k{k}_o{k0}_L{L}.txt"), "w").write(repr(ok) + "\n")
    elif sys.argv[1] == "score":
        k, k0, L = int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4])
        s, _, _, _ = solve(k, k0, L)
        print(f"k={k} K0={k0} L={L} dp={s}/256")
