/* dpk_rc.c — R-seed walk DP for L2.R2.rotate-1.
 *
 * Same architecture and conventions as dpk_rot.c (stride-1 transfer-matrix DP
 * over the in-program operand table, 8 loader-valid byte choices per free
 * cell, crazy-fill tail, conservative unscoreable windows).
 *
 * Family difference: the walk is  <ROT> <CRZ x (k-1)>  over cells
 * b+K0 .. b+K0+k-1.  ROT REPLACES the accumulator:
 *     A = rotr(m[b+K0])               (seed from the table)
 *     A = crazy(A, m[b+K0+1..])       (k-1 chain ops)
 * so the input-dependence enters only through WHICH table cells the sliding
 * window reads — same sharing structure as the base family.
 *
 * Why this family is the only complement: with ROT = "A <- rotr(m[d])", any
 * shared CRZ/ROT op pattern collapses to "only the LAST ROT matters" (every
 * earlier op's contribution is discarded when an R replaces A).  Patterns
 * with the last R at window position r>0 are congruent to R-at-0 with a
 * shifted K0 and a shorter chain.  So the exhaustive pattern space is
 * {no ROT (= dpk_rot's family, 62/256), first-op-ROT (= this file)}.
 * Measured neither > 62 = this family's gap; Fable 5's closure (closure.log,
 * variant B) says CRZ+ROT reaches 256/256 per-input at depth <= 5.
 *
 * usage: dpk_rc <spec> <k> <L> <K0> [emit]
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static const int OPS[8] = {4, 5, 23, 39, 40, 62, 68, 81};
static int crazy_trit(int a, int d) {
  static const int T[3][3] = {{1, 0, 0}, {1, 0, 2}, {2, 2, 1}};
  return T[d][a];
}
static unsigned crazy(unsigned a, unsigned d) {
  unsigned r = 0, f = 1;
  for (int i = 0; i < 10; i++) { r += (unsigned)crazy_trit(a % 3, d % 3) * f; a /= 3; d /= 3; f *= 3; }
  return r;
}
#define AMAX 700
#define ROTL(b) ((((b) << 1) | ((b) >> 7)) & 0xFF)
static unsigned rotr10(unsigned w) { return w / 3 + (w % 3) * 19683u; }
static int NV[AMAX], VAL[AMAX][8], BAD[AMAX];
static unsigned *MEMO;
static inline unsigned cz(unsigned acc, int v) {
  if (v >= 33 && v <= 126) return MEMO[(unsigned)(v - 33) * 59049u + acc];
  return crazy(acc, (unsigned)v);
}
int main(int argc, char **argv) {
  if (argc < 5) { fprintf(stderr, "usage: dpk_rc <spec> <k> <L> <K0> [emit]\n"); return 2; }
  FILE *f = fopen(argv[1], "r");
  if (!f) { perror("spec"); return 1; }
  int K = atoi(argv[2]), L = atoi(argv[3]), K0 = atoi(argv[4]);
  int emit = (argc > 5);
  if (K < 1) { fprintf(stderr, "k >= 1 required\n"); return 1; }
  for (int a = 0; a < AMAX; a++) { NV[a] = 1; VAL[a][0] = 33; BAD[a] = 1; }
  char kind[8]; int addr, val;
  while (fscanf(f, "%d %7s", &addr, kind) == 2) {
    if (addr < 0 || addr >= AMAX) { fprintf(stderr, "addr out of range\n"); return 1; }
    if (kind[0] == 'E') {
      int n = 0;
      for (int v = 33; v <= 126; v++) { int c = (v + addr) % 94; for (int i = 0; i < 8; i++) if (c == OPS[i]) { VAL[addr][n++] = v; break; } }
      NV[addr] = n; BAD[addr] = 0;
    } else {
      if (fscanf(f, "%d", &val) != 1) { fprintf(stderr, "bad spec\n"); return 1; }
      NV[addr] = 1; VAL[addr][0] = val; BAD[addr] = (kind[0] == 'X');
    }
  }
  fclose(f);
  MEMO = malloc(94ull * 59049 * sizeof(unsigned));
  for (int bi = 0; bi < 94; bi++) for (unsigned x = 0; x < 59049u; x++) MEMO[bi * 59049u + x] = crazy(x, (unsigned)(bi + 33));

  int LAST = 255 + K0 + K - 1;
  if (LAST >= AMAX) { fprintf(stderr, "AMAX too small\n"); return 1; }

  long SW = 1; for (int i = 0; i < K - 1; i++) SW *= 8;
  int *dp = malloc(SW * sizeof(int)), *nd = malloc(SW * sizeof(int));
  int amin = K0 + K - 1;                       /* walk's last cell for b = 0 */
  int rows = (L - 1) - amin + 1;               /* transition rows amin..L-1  */
  unsigned char *par = NULL; int *pst = NULL;
  if (emit) {
    par = calloc((size_t)rows * SW, 1);
    pst = malloc(sizeof(int) * (size_t)rows * SW);
  }
  for (long i = 0; i < SW; i++) dp[i] = 0;

  for (int r = 0; r < rows; r++) {
    int a = amin + r;
    for (long i = 0; i < SW; i++) nd[i] = -1;
    int b = a - (K0 + K - 1);
    int scor = (b >= 0 && b <= 255);
    for (int j = 0; j < K; j++) { int ad = b + K0 + j; if (ad < 0 || BAD[ad]) scor = 0; }
    for (long s = 0; s < SW; s++) {
      if (dp[s] < 0) continue;
      unsigned acc = 0; long t = s; int ok = 1;
      /* R seed: window cell j=0 (state bit 0 for K>=2). */
      if (K >= 2) {
        int ad0 = b + K0, ix0 = t & 7; t >>= 3;
        if (ad0 < 0 || ix0 >= NV[ad0]) { ok = 0; }
        else acc = rotr10((unsigned)VAL[ad0][ix0]);
      }
      /* CRZ chain over window cells j=1..K-2 (remaining state bits). */
      for (int j = 1; ok && j < K - 1; j++) {
        int ad = b + K0 + j, ix = t & 7; t >>= 3;
        if (ad < 0 || ix >= NV[ad]) { ok = 0; break; }
        acc = cz(acc, VAL[ad][ix]);
      }
      if (!ok) continue;
      for (int d = 0; d < NV[a]; d++) {
        unsigned r2 = (K == 1) ? rotr10((unsigned)VAL[a][d]) : cz(acc, VAL[a][d]);
        int sc = dp[s] + ((scor && (int)(r2 % 256) == ROTL(b)) ? 1 : 0);
        long ns = (K == 1) ? 0 : ((s >> 3) | ((long)d << (3 * (K - 2))));
        if (sc > nd[ns]) {
          nd[ns] = sc;
          if (emit) { par[(size_t)r * SW + ns] = (unsigned char)d; pst[(size_t)r * SW + ns] = (int)s; }
        }
      }
    }
    memcpy(dp, nd, SW * sizeof(int));
  }

  /* Tail: windows running past L into the crazy fill.  Sound only for K>=3
   * (the fill needs two basis cells inside the state); K<=2 tails stay
   * unscored (conservative). */
  int bestsc = -1; long bestst = 0;
  for (long s = 0; s < SW; s++) {
    if (dp[s] < 0) continue;
    unsigned cell[AMAX]; long t = s; int ok = 1;
    int base = L - (K - 1);
    for (int j = 0; j < K - 1; j++) {
      int ad = base + j, ix = t & 7; t >>= 3;
      if (ix >= NV[ad]) { ok = 0; break; }
      cell[ad] = (unsigned)VAL[ad][ix];
    }
    if (!ok) continue;
    if (K >= 3) {
      for (int i = L; i <= LAST; i++) cell[i] = crazy(cell[i - 1], cell[i - 2]);
    }
    int sc = dp[s];
    if (K >= 3) {
      for (int b = 0; b <= 255; b++) {
        if (b + K0 + K - 1 < L) continue;          /* scored in the DP body */
        int good = 1;
        for (int j = 0; j < K; j++) { int ad = b + K0 + j; if (ad < base || BAD[ad]) { good = 0; break; } }
        if (!good) continue;
        unsigned acc = rotr10(cell[b + K0]);
        for (int j = 1; j < K; j++) acc = cz(acc, (int)cell[b + K0 + j]);
        if ((int)(acc % 256) == ROTL(b)) sc++;
      }
    }
    if (sc > bestsc) { bestsc = sc; bestst = s; }
  }
  fprintf(stderr, "k=%d K0=%d L=%d RC best=%d/256\n", K, K0, L, bestsc);
  if (!emit) return 0;

  int ch[AMAX]; for (int i = 0; i < AMAX; i++) ch[i] = -1;
  long st = bestst;
  for (int r = rows - 1; r >= 0; r--) {
    int a = amin + r;
    int d = par[(size_t)r * SW + st]; int ps = pst[(size_t)r * SW + st];
    ch[a] = VAL[a][d]; st = ps;
  }
  /* st now encodes the choices for cells amin-(K-1) .. amin-2 (= K0 .. K0+K-2,
   * window cells j=0..K-2 of input b=0). */
  if (K >= 2) {
    long t = st;
    for (int j = 0; j < K - 1; j++) {
      int ad = amin - (K - 1) + j; int ix = (int)(t & 7); t >>= 3;
      if (ad >= 0 && ix < NV[ad]) ch[ad] = VAL[ad][ix];
    }
  }
  for (int a = 0; a < amin - (K - 1) && a < L; a++) ch[a] = VAL[a][0];
  for (int a = 0; a < L; a++) if (ch[a] < 33 || ch[a] > 126) ch[a] = VAL[a][0];
  for (int a = 0; a < L; a++) printf("%d %d\n", a, ch[a]);
  return 0;
}
