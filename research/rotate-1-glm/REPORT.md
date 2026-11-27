# L2.R2.rotate-1 — campaña GLM (opencode_explorer) — 2026-11-27

## Resultado: 68/256 (récord anterior: Fable 5, 62/256; sesión previa mía: 63/256)

**Nuevo récord: familia STRIDE-S** (el walk salta celdas de S en S; el DP se
parte en clases de residuo (K0+b)%S independientes). Testigo canónico:

| config | archivo | sha256 | harness passed |
|---|---|---|---|
| **k=5 K0=3 S=2 park106** | cand_p106_k5_o3_s2_L256.mal | 8b295525d8a0fed0ea4467972488d56a930ab9afea13f4e919bbf5bdd10c148d | **68/256** |

dp == model == harness == 68 (DP exacto `dpk_s2` validado contra fuerza
bruta en 4 configs chicos — `validate_s2.py` ALL OK; simulador `mal.py`;
harness nativo `malbolge-rungs verify --rung L2.R2.rotate-1`, JSON
`cand_p106_k5_o3_s2_L256.verify.json`). `all_passed: false`/exit=1 es
normal: el score del rung son los casos que pasan, no all-or-nothing.

Witnesses de la sesión previa (63/256, todos con harness nativo):

| config | archivo | sha256 | harness passed |
|---|---|---|---|
| k=7 K0=1 S=1 | cand_p106_k7_o1_L256.mal | ee9a002ff749a132940e709892df2b11c400a34954b623a87af2eb645bdf7c2b | 63/256 |
| k=5 K0=3 S=1 | cand_p106_k5_o3_L256.mal | 5be6405e608970e9b6695223a92d7706cb0bcdbb0a2fe21a6320d0910fcf2076 | 63/256 |
| k=7 K0=5 S=1 | cand_p106_k7_o5_L256.mal | 3c3871ca4177d559224d97fb2bd5562434aa7e36e87bf42c1d8845b3f10edb09 | 63/256 |

Alternos stride-S verificados nativamente (dp == model == harness en todos):

| config | archivo | sha256 | harness passed |
|---|---|---|---|
| park71 k=5 K0=3 S=2 | cand_p71_k5_o3_s2_L256.mal | 720af055bacbf716e26f40e01d377b2482ac621f681eb9b96d7151cb01ff2e78 | 66/256 |
| k=5 K0=5 S=3 | cand_p106_k5_o5_s3_L256.mal | e08282101a7ca71290cae025d0b0ad6a7be883358faa93a5f086b7b10e119ebd | 66/256 |
| k=5 K0=1 S=3 | cand_p106_k5_o1_s3_L256.mal | 4687296e4c2c0dd08b1b38fb3981d84f79c80c381d59b0821313a21da7efb305 | 65/256 |
| k=7 K0=8 S=2 | cand_p106_k7_o8_s2_L256.mal | 4731d69b9f862ac2587ac87b38cf5996d1601823265aca797fd2b2f22121c7da | 64/256 |
| k=7 K0=1 S=2 | cand_p106_k7_o1_s2_L256.mal | fc7b0d23f26fe0ce9d98ebd990a3bceb371b2c8dcaa6c43a71c691d8ee6a946a | 64/256 |

Nueve testigos nativos en total (68/66/66/65/64/64 stride-S + los tres 63
de S=1).

## Método (de dónde sale el salto 63 → 68)

1. **Familia stride-1 cerrada a fondo** (sesión previa + cola K0 11..23 hoy,
   `k0ext_sweep.log`): techo 63 en k=7 K0=1 / k=5 K0=3 / k=7 K0=5, park106.
   La cola de K0 no esconde nada (máx real 61 en K0≥9).
2. **Stride-S = walk CRZ en b+K0, b+K0+S, …** con S-1 NOPs entre CRZs
   (código P = 10+K0+k+(k-1)(S-1) ≤ 40). Los inputs se parten en S clases
   de residuo (K0+b)%S: las clases no comparten NINGUNA celda → el score
   total es la suma de los DP por clase. Dos niveles de desacoplamiento:
   b y b+1 ya no pelean por las mismas celdas; la compartición fuerte
   queda con b±S (misma cadena desplazada S celdas).
3. **dpk_s2** (score+emit,.cols S): validado contra fuerza bruta exacta en
   S=2,3 × k=2,3 (`validate_s2.py` ALL OK) antes de usarlo; el pico del
   barrido real (stride_sweep.log, 396 configs): p106 k=5 K0=3 S=2 = 68,
   a 1 del techo idealizado de ese config (np106/idl = 69): con S=2 los
   pins del park106 caen en ventanas muertas casi gratis.
4. Ensamblado con `build_ps.py` (= build_p106.py con walk stride y park
   parametrizable): dp=68, model=68, harness nativo=68. Tres cuentas exactas.

## Archivos

- `cand_p106_k5_o3_s2_L256.mal` + `.verify.json` + `covered_*.txt` — récord 68.
- `cand_p106_k{5,7}_o{1,3,5}_L256.mal` + verify JSON — witnesses 63 (S=1).
- `build_ps.py` — ensamblador/medidor stride-S park106/71
  (`python3 build_ps.py one 5 3 2 256` reproduce el récord).
- `dpk_s2.c` — DP stride-S (S 2..4), `validate_s2.py` su validación brute.
- `dpk_rot_s.c` / `dpk_rc.c` — DP stride-1 base y R-seed (cerrados).
- `stride_sweep.log` (396 configs S∈{2,3}×k∈{5,6,7}), `k0ext_sweep.log`
  (cola K0), `park_sweep.log` (desglose de pins stride-1).
- `spec_p106_7_o1.txt` / `sol_p106_7_o1.txt` — spec y solución S=1 canónico.
- `PROCESS-fable5.md` — bitácora completa.

## Estado y frentes

- **Cierre del espacio medible** (extension_sweep.log, 592 configs con
  dpk_s2b — S≤12 tras re-validación brute que incluyó S=5):
  - S domina la curva: S=2 → 68 (récord), S=3 → 66, S=4 → 62, S=5 → 57.
  - k=4 (S 2..5, K0 completo) y spots k=8 (S 2,3,4): fuera del top-10 (<62).
  - Probe premix-J idealizado (J=1..9, idl, k∈{5,7}): J-invariante en 69 —
    el premix NO añade nada sobre stride (candidato cerrado también aquí).
  - Techo idealizado del config récord: 69 (los pins del park costean 1;
    las rutas/pins de este prólogo están probadas únicos → 68 es el máximo
    construible de la familia con este prólogo).
- Todo probado con conteos que coinciden tres veces: DP exacto validado
  contra fuerza bruta (dpk_s2/dpk_s2b), modelo VM (mal.py), harness nativo.
- Envío a intake: PENDIENTE de aprobación explícita de Danny (regla del
  swarm: no submit sin ok). Nada enviado.
- Única vía a más de 68: un prólogo de otro genus (ruteo JMP/indirect-jump
  en vez del park doble-crazy; ver leads MB-DATABASE / Fibonalgge E01/E02).
  Es un programa de investigación nuevo, no un barrido.
