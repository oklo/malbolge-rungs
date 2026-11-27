/* dpk_rot_s.c — score-only variant of dpk_rot.c (base walk family).
 *
 * Identical DP semantics; the parent/predecessor tables (par: AMAX*SW bytes,
 * pst: AMAX*SW*4 bytes — 7.4 GB at k=8) are allocated ONLY in emit mode, so
 * k=8/K0 sweeps fit in memory: dp/nd are 8.4 MB each at SW=8^7.
 *
 * The 2026-08-10 record (docs/attempts/2026-08-10-claude-rotate-1.md) notes
 * "k = 8 needs 8^7 = 2.1M states and was not run" — this file exists to run it.
 *
 * usage: dpk_rot_s <spec> <k> <L> <K0> <J> [emit]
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
static int J;
static unsigned rotr10(unsigned w) { return w / 3 + (w % 3) * 19683u; }
static unsigned ACC0(unsigned b) { unsigned x = b; for (int i = 0; i < J; i++) x = rotr10(x); return x; }
static int NV[AMAX], VAL[AMAX][8], BAD[AMAX];
static unsigned *MEMO;
static inline unsigned cz(unsigned acc, int v) {
  if (v >= 33 && v <= 126) return MEMO[(v - 33) * 59049u + acc];
  return crazy(acc, (unsigned)v);
}
int main(int argc, char **argv) {
  if (argc < 6) { fprintf(stderr, "usage: dpk_rot_s <spec> <k> <L> <K0> <J> [emit]\n"); return 2; }
  FILE *f = fopen(argv[1], "r");
  if (!f) { perror("spec"); return 1; }
  int K = atoi(argv[2]), L = atoi(argv[3]), K0 = atoi(argv[4]); J = atoi(argv[5]);
  int emit = (argc > 6);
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
  int amin = K0 + K - 1;
  int rows = (L - 1) - amin + 1;
  unsigned char *par = NULL; int *pst = NULL;
  if (emit) {
    par = calloc((size_t)rows * SW, 1);
    pst = malloc(sizeof(int) * (size_t)rows * SW);
  }
  for (long i = 0; i < SW; i++) dp[i] = 0;

  for (int a = amin; a < L; a++) {
    int r = a - amin;
    for (long i = 0; i < SW; i++) nd[i] = -1;
    int b = a - (K0 + K - 1);
    int scor = (b >= 0 && b <= 255);
    for (int j = 0; j < K; j++) { int ad = b + K0 + j; if (ad < 0 || BAD[ad]) scor = 0; }
    for (long s = 0; s < SW; s++) {
      if (dp[s] < 0) continue;
      unsigned acc = ACC0(b < 0 ? 0 : b); long t = s; int ok = 1;
      for (int j = 0; j < K - 1; j++) {
        int ad = b + K0 + j, ix = t & 7; t >>= 3;
        if (ad < 0 || ix >= NV[ad]) { ok = 0; break; }
        acc = cz(acc, VAL[ad][ix]);
      }
      if (!ok) continue;
      for (int d = 0; d < NV[a]; d++) {
        unsigned r2 = cz(acc, VAL[a][d]);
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

  int bestsc = -1; long bestst = 0;
  for (long s = 0; s < SW; s++) {
    if (dp[s] < 0) continue;
    unsigned cell[AMAX]; long t = s; int ok = 1;
    int base = L - (K - 1);
    for (int j = 0; j < K - 1; j++) { int ad = base + j, ix = t & 7; t >>= 3; if (ix >= NV[ad]) { ok = 0; break; } cell[ad] = (unsigned)VAL[ad][ix]; }
    if (!ok || K < 3) { if (dp[s] > bestsc) { bestsc = dp[s]; bestst = s; } continue; }
    for (int i = L; i <= LAST; i++) cell[i] = crazy(cell[i - 1], cell[i - 2]);
    int sc = dp[s];
    for (int b = 0; b <= 255; b++) {
      if (b + K0 + K - 1 < L) continue;
      int good = 1;
      for (int j = 0; j < K; j++) { int ad = b + K0 + j; if (ad < base || BAD[ad]) { good = 0; break; } }
      if (!good) continue;
      unsigned acc = ACC0((unsigned)b);
      for (int j = 0; j < K; j++) acc = cz(acc, (int)cell[b + K0 + j]);
      if ((int)(acc % 256) == ROTL(b)) sc++;
    }
    if (sc > bestsc) { bestsc = sc; bestst = s; }
  }
  fprintf(stderr, "k=%d K0=%d L=%d J=%d best=%d/256\n", K, K0, L, J, bestsc);
  if (!emit) return 0;

  int ch[AMAX]; for (int i = 0; i < AMAX; i++) ch[i] = -1;
  long st = bestst;
  for (int r = rows - 1; r >= 0; r--) {
    int a = amin + r;
    int d = par[(size_t)r * SW + st]; int ps = pst[(size_t)r * SW + st];
    ch[a] = VAL[a][d]; st = ps;
  }
  { long t = st; for (int j = 0; j < K - 1; j++) { int ad = amin - (K - 1) + j; int ix = (int)(t & 7); t >>= 3; if (ad >= 0 && ix < NV[ad]) ch[ad] = VAL[ad][ix]; } }
  for (int a = 0; a < amin - (K - 1) && a < L; a++) ch[a] = VAL[a][0];
  for (int a = 0; a < L; a++) if (ch[a] < 33 || ch[a] > 126) ch[a] = VAL[a][0];
  for (int a = 0; a < L; a++) printf("%d %d\n", a, ch[a]);
  return 0;
}
