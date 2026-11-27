#!/usr/bin/env python3
"""validate_s2.py — brute-force cross-check of dpk_s2 on tiny L configs.

Mirrors dpk_s2 semantics exactly: residue classes by (K0+b) % S are
independent (disjoint cell lattices); windows must lie fully inside
[P, L-1]; score iff crazy-chain of k operands maps b -> rotl8(b).
"""
import os, sys, subprocess, itertools

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "xor-1-push"))
import mal

OPS = mal.VALID_CODES
PROLOGUE = [23, 40, 40, 40, 62, 62, 40, 40, 40]


def code_ops(k, k0, S):
    walk = [62]
    for _ in range(k - 1):
        walk += [68] * (S - 1) + [62]
    return PROLOGUE + [68] * (k0 - 1) + walk + [5, 81]


def gen_spec(k, k0, S, L):
    ops = code_ops(k, k0, S)
    P = len(ops)
    assert P <= L - 4, P
    prog = []
    for a, op in enumerate(ops):
        b = mal.byte_for(op, a)
        assert b is not None, (a, op)
        prog.append(b)
    lines = []
    for a in range(L):
        if a < P:
            lines.append(f"{a} X {mal.XLAT2[prog[a]-33]}")
        else:
            lines.append(f"{a} E")
    return "\n".join(lines) + "\n", P


def vb(a):
    return [v for v in range(33, 127) if mal.code_of(v, a) in OPS]


T = ((1, 0, 0), (1, 0, 2), (2, 2, 1))


def crazy(a, d):
    r, f = 0, 1
    for _ in range(10):
        r += T[d % 3][a % 3] * f
        a //= 3
        d //= 3
        f *= 3
    return r


def rotl8(b):
    return ((b << 1) | (b >> 7)) & 0xFF


def brute(k, k0, S, L):
    _, P = gen_spec(k, k0, S, L)
    total = 0
    detail = []
    for r in range(S):
        inputs = [b for b in range(256)
                  if (k0 + b) % S == r
                  and all(P <= k0 + b + S * j <= L - 1 for j in range(k))]
        cells = sorted({k0 + b + S * j for b in inputs for j in range(k)})
        best = 0
        for combo in itertools.product(*[vb(c) for c in cells]):
            cm = dict(zip(cells, combo))
            hits = 0
            for b in inputs:
                acc = b
                for j in range(k):
                    acc = crazy(acc, cm[k0 + b + S * j])
                if acc % 256 == rotl8(b):
                    hits += 1
            if hits > best:
                best = hits
        detail.append((r, len(inputs), best))
        total += best
    return total, detail


def dp(k, k0, S, L):
    spec, P = gen_spec(k, k0, S, L)
    sp = os.path.join(HERE, f"spec_val_{k}_{k0}_{S}_{L}.txt")
    open(sp, "w").write(spec)
    r = subprocess.run([os.path.join(HERE, "dpk_s2"), sp, str(k), str(L), str(k0), "0", str(S)],
                       capture_output=True, text=True)
    os.unlink(sp)
    line = [l for l in r.stderr.strip().splitlines() if "best=" in l][-1]
    return int(line.split("best=")[1].split("/")[0]), r.stderr


if __name__ == "__main__":
    cfgs = [(2, 1, 2, 20), (3, 1, 2, 26), (2, 2, 3, 30), (3, 1, 3, 34)]
    allok = True
    for k, k0, S, L in cfgs:
        bt, detail = brute(k, k0, S, L)
        dt, err = dp(k, k0, S, L)
        ok = (bt == dt)
        allok = allok and ok
        print(f"k={k} K0={k0} S={S} L={L}: brute={bt} dp={dt} {'OK' if ok else 'MISMATCH'}  {detail}")
        if not ok:
            print(err)
    print("ALL OK" if allok else "FAILED")
