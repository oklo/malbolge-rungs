/* dpk_s2.c — stride-S walk DP for rotate-1 (score + emit).
 *
 * Window cells for input b: ad_j = b + K0 + S*j, j = 0..k-1 (S >= 2).
 * Code walk ops: k CRZ with S-1 NOPs between  -> P = 10 + K0 + k + (k-1)(S-1).
 *
 * Inputs split into S independent residue classes by (K0+b) mod S: an S=2 walk
 * reads only even-offset cells for one class and odd-offset for the other.
 * Classes share NO cells, so total best = sum of per-class DP bests.
 * Tail inputs whose windows cross L-1 are EXCLUDED (conservative): the crazy
 * fill chain crosses classes at the tail, so we only score in-program windows.
 *
 * Derived from dpk_rot_s.c (validated end-to-end at k=7/K0=1 -> 62/256).
 * usage: dpk_s2 <spec> <k> <L> <K0> <J> <S> [emit]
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
  if (argc < 7) { fprintf(stderr, "usage: dpk_s2 <spec> <k> <L> <K0> <J> <S> [emit]\n"); return 2; }
  FILE *f = fopen(argv[1], "r");
  if (!f) { perror("spec"); return 1; }
  int K = atoi(argv[2]), L = atoi(argv[3]), K0 = atoi(argv[4]), J = atoi(argv[5]), S = atoi(argv[6]);
  int emit = (argc > 7);
  if (S < 2 || S > 12) { fprintf(stderr, "S must be 2..4\n"); return 1; }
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

  long SW = 1; for (int i = 0; i < K - 1; i++) SW *= 8;
  int *dp = malloc(SW * sizeof(int)), *nd = malloc(SW * sizeof(int));
  int total = 0;

  for (int r = 0; r < S; r++) {
    int s0 = K0; while (s0 % S != r % S) s0++;
    int A0 = s0 + S * (K - 1);
    if (A0 > L - 1) { fprintf(stderr, "  class %d: no rows\n", r); continue; }
    int rows = ((L - 1) - A0) / S + 1;
    unsigned char *par = NULL; int *pst = NULL;
    if (emit) { par = calloc((size_t)rows * SW, 1); pst = malloc(sizeof(int) * (size_t)rows * SW); }
    for (long i = 0; i < SW; i++) dp[i] = 0;

    for (int a = A0; a <= L - 1; a += S) {
      int rw = (a - A0) / S;
      for (long i = 0; i < SW; i++) nd[i] = -1;
      int b = a - S * (K - 1) - K0;
      int scor = (b >= 0 && b <= 255);
      if (scor) { for (int j = 0; j < K; j++) { int ad = b + K0 + S * j; if (ad < 0 || ad >= AMAX || BAD[ad]) { scor = 0; break; } } }
      for (long s = 0; s < SW; s++) {
        if (dp[s] < 0) continue;
        unsigned acc = ACC0(b < 0 ? 0 : (unsigned)b); long t = s; int ok = 1;
        for (int j = 0; j < K - 1; j++) {
          int ad = a - S * (K - 1) + S * j, ix = t & 7; t >>= 3;
          if (ad < 0 || ad >= AMAX || ix >= NV[ad]) { ok = 0; break; }
          acc = cz(acc, VAL[ad][ix]);
        }
        if (!ok) continue;
        for (int d = 0; d < NV[a]; d++) {
          unsigned r2 = cz(acc, VAL[a][d]);
          int sc = dp[s] + ((scor && (int)(r2 % 256) == ROTL(b)) ? 1 : 0);
          long ns = (K == 1) ? 0 : ((s >> 3) | ((long)d << (3 * (K - 2))));
          if (sc > nd[ns]) {
            nd[ns] = sc;
            if (emit) { par[(size_t)rw * SW + ns] = (unsigned char)d; pst[(size_t)rw * SW + ns] = (int)s; }
          }
        }
      }
      memcpy(dp, nd, SW * sizeof(int));
    }

    int bestsc = -1; long bestst = 0;
    for (long s = 0; s < SW; s++) if (dp[s] > bestsc) { bestsc = dp[s]; bestst = s; }
    fprintf(stderr, "  class r=%d rows=%d best=%d\n", r, rows, bestsc);
    total += (bestsc > 0 ? bestsc : 0);
    if (emit && bestsc > 0) {
      int ch[AMAX]; for (int i = 0; i < AMAX; i++) ch[i] = -1;
      long st = bestst;
      for (int rw = rows - 1; rw >= 0; rw--) {
        int a = A0 + rw * S;
        int d = par[(size_t)rw * SW + st], ps = pst[(size_t)rw * SW + st];
        ch[a] = VAL[a][d]; st = ps;
      }
      { long t = st; for (int j = 0; j < K - 1; j++) { int ad = A0 - S * (K - 1) + S * j, ix = (int)(t & 7); t >>= 3; if (ad >= 0 && ix < NV[ad]) ch[ad] = VAL[ad][ix]; } }
      for (int a = 0; a < AMAX; a++) if (ch[a] >= 0) printf("%d %d\n", a, ch[a]);
    }
    free(par); free(pst);
    if (emit) fflush(stdout);
  }
  fprintf(stderr, "k=%d K0=%d S=%d L=%d J=%d best=%d/256 tail=excluded\n", K, K0, S, L, J, total);
  return 0;
}
