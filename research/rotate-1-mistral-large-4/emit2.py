#!/usr/bin/env python3
"""Assembler for L2.R2.rotate-1: IN -> park b at 72 and 107 -> premix rotr^J on 107
-> pointer d = b+1 via 72 -> NOP x (K0-1) -> CRZ x k (table at b+K0..) -> OUT, HLT."""
import os, subprocess, sys
from collections import deque
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "xor-1-push"))
import mal

OPS = {"jmp": 4, "out": 5, "in": 23, "rot": 39, "movd": 40, "crz": 62, "nop": 68, "hlt": 81}
FIXED_PINS = {40: 122, 123: 70, 71: 121, 72: 121, 106: 121, 107: 121}

class Nav(Exception):
    pass

def legal(addr):
    return sorted(mal.legal_bytes(addr).values())

class Asm:
    def __init__(self):
        self.code = []
        self.pins = dict(FIXED_PINS)
        self.D = 0
        self.log = []

    def is_free(self, a):
        return 75 <= a <= 122 and a not in self.pins and a not in (106, 107)

    def mem(self, a):
        if a in self.pins:
            return self.pins[a]
        if a < len(self.code):
            return mal.byte_for(OPS[self.code[a]], a)
        raise Nav(f"mem read at unplanned cell {a}")

    def ins(self, name, note=""):
        if len(self.code) == 40 and name != "nop":
            self.ins("nop", "pad40")
        self.code.append(name)
        self.log.append(f"C={len(self.code)-1:3d} {name:4s} D={self.D:3d} {note}")
        if name == "movd":
            self.D = self.mem(self.D) + 1
        else:
            self.D += 1
        self.D %= 59049

    def nop(self):
        self.ins("nop")

    def movd(self):
        self.ins("movd")

    def rot(self, note=""):
        self.ins("rot", note)

    def crz(self, note=""):
        self.ins("crz", note)

    def _route(self, D, T, budget=16):
        if D == T:
            return []
        prev = {D: None}
        q = deque([D])
        while q:
            x = q.popleft()
            outs = []
            if x + 1 <= 126:
                outs.append((x + 1, ("nop",)))
            if x in self.pins:
                outs.append((self.pins[x] + 1, ("movd",)))
            elif self.is_free(x):
                for v in legal(x):
                    nd = v + 1
                    if 60 <= nd <= 126:
                        outs.append((nd, ("movd", x, v)))
            elif x < len(self.code):
                b = mal.byte_for(OPS[self.code[x]], x)
                outs.append((b + 1, ("movd",)))
            for nd, step in outs:
                if nd not in prev:
                    prev[nd] = (x, step)
                    if nd == T:
                        path = []
                        cur = T
                        while prev[cur] is not None:
                            cur, st = prev[cur]
                            path.append(st)
                        path.reverse()
                        if len(path) > budget:
                            raise Nav(f"route {D}->{T} too long {len(path)}")
                        return path
                    q.append(nd)
        raise Nav(f"no route {D}->{T}")

    def nav(self, T, budget=16):
        guard = 0
        while self.D != T:
            guard += 1
            assert guard < 30, f"nav thrash D={self.D} T={T}"
            path = self._route(self.D, T, budget)
            for step in path:
                if step[0] == "nop":
                    self.nop()
                else:
                    if len(step) == 3:
                        _, addr, val = step
                        if addr not in self.pins:
                            self.pins[addr] = val
                    self.movd()
        assert self.D == T

    def build_head_parks(self):
        self.ins("in")
        self.ins("movd")   # D: 1 -> 40 (mem[1]=39)
        self.ins("movd")   # D: 40 -> 123 (pin 122)
        self.ins("movd")   # D: 123 -> 71 (pin 70)
        self.ins("crz")    # D=71 (121)
        self.ins("crz")    # D=72 (121) -> mem[72]=b, a=b; D=73
        self.nav(106)
        self.ins("crz")    # D=106 (121)
        self.ins("crz")    # D=107 (121) -> mem[107]=b, a=b; D=108

    def build_premix(self, J):
        for i in range(J):
            self.nav(107)
            self.rot(f"premix {i+1}/{J}")

    def build_tail(self, k, k0, S=1, pad=0):
        for _ in range(pad):
            self.nop()
        self.nav(72)
        self.movd_pos = len(self.code)
        self.ins("movd")   # D = mem[72] = b -> b+1
        for _ in range(k0 - 1):
            self.nop()
        for j in range(k):
            self.crz()
            if j < k - 1:
                for _ in range(S - 1):
                    self.nop()
        self.ins("out")
        self.ins("hlt")

    def finish(self, L, table=None):
        P = len(self.code)
        prog = [None] * L
        for a, op in enumerate(self.code):
            prog[a] = mal.byte_for(OPS[op], a)
        for a, v in self.pins.items():
            if a < L:
                if a < P and a != 40:
                    raise Nav(f"pin {a} inside code P={P}")
                prog[a] = v
        for a in range(L):
            if prog[a] is None:
                if table and a in table:
                    v = table[a]
                    assert v in mal.legal_bytes(a).values(), (a, v)
                    prog[a] = v
                else:
                    prog[a] = legal(a)[0]
            assert mal.code_of(prog[a], a) in mal.VALID_CODES, (a, prog[a])
        return bytes(prog), P

    def spec(self, L):
        P = len(self.code)
        out = []
        for a in range(L):
            if a < P or a in (71, 72, 106, 107):
                # code cells and park cells (rewritten at runtime, b-dependent)
                out.append(f"{a} X {mal.byte_for(OPS[self.code[a]], a) if a < P else self.pins[a]}")
            elif a in self.pins:
                out.append(f"{a} F {self.pins[a]}")
            else:
                out.append(f"{a} E")
        return "\n".join(out) + "\n", P

def rotlb(b):
    return ((b << 1) | (b >> 7)) & 0xFF

def measure(progbytes):
    ok = []
    for b in range(256):
        out, st, _ = mal.run(list(progbytes), [b])
        if st == "Halted" and out == bytes([rotlb(b)]):
            ok.append(b)
    return ok

def dp_solve(spec, k, k0, L, J, emit=False, S=1):
    sp = "/tmp/opencode/spec_e2.txt"
    open(sp, "w").write(spec)
    cmd = ["./dpk3", sp, str(k), str(L), str(k0), str(S), "1", str(J)] + (["emit"] if emit else [])
    r = subprocess.run(cmd, capture_output=True, text=True)
    score = int(r.stderr.strip().split("best=")[1].split("/")[0])
    table = {}
    if emit:
        for line in r.stdout.strip().splitlines():
            a, v = line.split()
            table[int(a)] = int(v)
    return score, table

if __name__ == "__main__":
    J, k, k0, L = (int(x) for x in sys.argv[1:5])
    S = int(sys.argv[5]) if len(sys.argv) > 5 else 1
    walk_len = k + (k - 1) * (S - 1)
    pad = 0
    while True:
        asm = Asm()
        asm.build_head_parks()
        asm.build_premix(J)
        asm.build_tail(k, k0, S=S, pad=pad)
        P0 = len(asm.code)
        if P0 <= 40 or P0 - walk_len - 2 > 40:
            break
        pad += 2
    spec, P = asm.spec(L)
    c0 = P - walk_len - 2
    k0_eff = c0 - asm.movd_pos
    score, table = dp_solve(spec, k, k0_eff, L, J, emit=True, S=S)
    print(f"  (k0_eff={k0_eff} S={S})", end=" ")
    prog, P2 = asm.finish(L, table)
    ok = measure(prog)
    print(f"J={J} k={k} K0={k0} L={L}: DP={score}/256 assembled={len(ok)}/256 P={P} len={len(prog)}")
    if len(ok) >= score - 2:
        path = os.path.join(HERE, f"cand_e2_J{J}_k{k}_o{k0}_L{L}.mal")
        open(path, "wb").write(prog)
        print("wrote", path)
    else:
        print("MISMATCH; log tail:")
        for line in asm.log[-20:]:
            print("  ", line)
