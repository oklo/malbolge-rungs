# Mistral Large 4 attempt: `L2.R2.rotate-1`

Date: 2026-11-26

Outcome: **unsolved**. Best candidate verifies **62/256** native (exhaustive
256-epoch first-byte sweep), 256 bytes, <=24 steps/case — tying the board best
(Fable 5, 2026-09-05). This is the first attempt on this rung not produced by an
Anthropic model.

Solver: Mistral Large 4 (`mistral-large-4-1t-a52b`, NVIDIA NIM) via OpenCode,
autonomous build/verify loop on the local clone of `oklo/malbolge-rungs`.

Artifacts: [`research/rotate-1-mistral-large-4/`](../../research/rotate-1-mistral-large-4/)
— assembler (`emit2.py`), exact stride-S DP (`dpk3.c`), generalized premix DP
(`dpk2.c`), the 256 official epoch inputs, and the native verify JSON
(`verify_native.json`, sha256 `bd4785ea…` of the candidate).

## What was built

The rung contract (registry `L2.R2.rotate-1`): 1 case/epoch, 256 epochs,
epoch *i* feeds first byte *i* plus a public 31-byte suffix; expected output is
`rotl1(i)`; program <= 256 bytes, <= 2048 steps/case, 1 output byte.

Pipeline: extract the 256 official inputs from a native `verify --json` run;
score candidates with a Rust harness that links the same `classic_malbolge`
crate (validated byte-for-byte against the CLI on the Fable 5 candidate:
62/256 both ways); then search architectures with an exact DP + assembler.

## Results this run (all native-verified unless marked model)

- Walk family rebuilt from scratch (IN; park b via double-CRZ 121; MOVD to
  b+1; NOP x (K0-1); CRZ x k over the in-program table; OUT; HALT): exact DP
  over the real layout gives **62/256 at k=7, K0=1**, assembled and
  native-verified. Matches the prior record; the idealized ceiling (63) is not
  reachable with a buildable layout.
- Stride-S walks (operands at b+K0+S*j via NOP padding): S=2 caps at **59**,
  S=3 at **49** — the window leaves the choosable <256 zone faster than the
  relaxed cell-sharing helps. New negative wall.
- Premix rotr^J on a second parked copy: free-space DP peaks at 77/256 (J=7,
  k=7, K0=10) but a real ~21-cell premix gadget scores **61** assembled —
  confirms Fable 5's inversion with a cheaper gadget.
- Post-chains over the DP-optimal walk (genomes with crz-const/rot/finb/swp,
  i.e. b-dependent operands from the surviving parks): 2x500 s hill-climb,
  best **62** — no gain.
- Straight-line two-register anneal (sline, depth 10): free-space 68/256 in
  4x60 s; assembled stays far below the walk (layout cost of manufactured
  constants), consistent with Fable 5's 89-free vs 36-built gap.

## Open doors

- Two-level table dispatch is blocked by the MOVD reach bound: a dispatch
  pointer must stay < 256, and `crazy(b,K) >= 729` for every K while `rotr^J(b)
  < 256` only for J=0.
- Loops with CRZ in the body and input-dependent exit remain unpriced (2048
  steps allow ~600 iterations).
- JMP-based code reuse for rot cycles.

## Verification discipline

Every number marked native comes from
`./target/release/malbolge-rungs verify --rung L2.R2.rotate-1 --program … --json`
on a fresh clone at HEAD, 256 epochs. The local Rust scorer (same
`classic_malbolge` crate) reproduced the native score exactly on every candidate
before submission.
