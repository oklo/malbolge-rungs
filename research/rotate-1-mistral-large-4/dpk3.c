/* Stride-S walk DP for L2.R2.rotate-1.
 * Input b uses operand cells b+K0+S*j, j=0..K-1 (via NOP padding between CRZs).
 * Windows of b and b+S overlap in K-1 cells -> per-residue-class transfer DP.
 * Windows with any cell >= L or BAD are not scored (conservative, no fill tail).
 * usage: dpk3 <spec> <k> <L> <K0> <S> <mode> [J|KP] [emit]
 *   mode 1: ACC0 = rotr^J(b); mode 2: ACC0 = crazy(b,KP); mode 3: both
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
static int J, MODE; static unsigned KP;
static unsigned rotr10(unsigned w) { return w / 3 + (w % 3) * 19683u; }
static unsigned ACC0(unsigned b) {
  unsigned x = b;
  if (MODE == 1 || MODE == 3) { for (int i = 0; i < J; i++) x = rotr10(x); }
  if (MODE == 2 || MODE == 3) x = crazy(x, KP);
  return x;
}
static int NV[AMAX], VAL[AMAX][8], BAD[AMAX];
static unsigned *MEMO;
static inline unsigned cz(unsigned acc, int v) {
  if (v >= 33 && v <= 126) return MEMO[(v - 33) * 59049u + acc];
  return crazy(acc, (unsigned)v);
}
int main(int argc, char **argv) {
  if (argc < 8) { fprintf(stderr, "usage: dpk3 <spec> <k> <L> <K0> <S> <mode> [J|KP] [emit]\n"); return 2; }
  FILE *f = fopen(argv[1], "r");
  if (!f) { perror("spec"); return 1; }
  int K = atoi(argv[2]), L = atoi(argv[3]), K0 = atoi(argv[4]), S = atoi(argv[5]);
  MODE = atoi(argv[6]);
  if (MODE == 1) J = atoi(argv[7]);
  else if (MODE == 2) KP = (unsigned)strtoul(argv[7], 0, 10);
  else if (MODE == 3) { J = atoi(argv[7]); KP = (unsigned)strtoul(argv[8], 0, 10); }
  int emit = (argc > (MODE == 3 ? 9 : 8));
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
  unsigned char *par = calloc((size_t)AMAX * SW, 1);
  int *pst = malloc(sizeof(int) * (size_t)AMAX * SW);
  int ch[AMAX]; for (int i = 0; i < AMAX; i++) ch[i] = -1;
  int total = 0;

  for (int r = 0; r < S; r++) {
    for (long i = 0; i < SW; i++) dp[i] = 0;
    for (int b = r; b <= 255; b += S) {
      int a = b + K0 + S * (K - 1);
      if (a >= L) break;                       /* later b in class only worse */
      for (long i = 0; i < SW; i++) nd[i] = -1;
      int scor = 1;
      for (int j = 0; j < K; j++) { int ad = b + K0 + S * j; if (ad < 0 || ad >= L || BAD[ad]) scor = 0; }
      for (long s = 0; s < SW; s++) {
        if (dp[s] < 0) continue;
        unsigned acc = ACC0((unsigned)b); long t = s; int ok = 1;
        for (int j = 0; j < K - 1; j++) {
          int ad = b + K0 + S * j, ix = t & 7; t >>= 3;
          if (ad < 0 || ix >= NV[ad]) { ok = 0; break; }
          acc = cz(acc, VAL[ad][ix]);
        }
        if (!ok) continue;
        for (int d = 0; d < NV[a]; d++) {
          unsigned rr = cz(acc, VAL[a][d]);
          int sc = dp[s] + ((scor && (int)(rr % 256) == ROTL(b)) ? 1 : 0);
          long ns = (s >> 3) | ((long)d << (3 * (K - 2)));
          if (sc > nd[ns]) { nd[ns] = sc; par[(size_t)a * SW + ns] = (unsigned char)d; pst[(size_t)a * SW + ns] = (int)s; }
        }
      }
      memcpy(dp, nd, SW * sizeof(int));
    }
    int bestsc = -1; long bestst = 0;
    for (long s = 0; s < SW; s++) if (dp[s] > bestsc) { bestsc = dp[s]; bestst = s; }
    total += bestsc < 0 ? 0 : bestsc;
    if (emit) {
      long st = bestst;
      /* walk back: need per-b states; redo forward storing nothing... simpler: rerun storing */
    }
  }
  fprintf(stderr, "k=%d K0=%d S=%d L=%d mode=%d J=%d KP=%u best=%d/256\n", K, K0, S, L, MODE, J, KP, total);
  if (!emit) return 0;
  /* emit: rerun per class, storing parent chain, then print choices */
  for (int r = 0; r < S; r++) {
    for (long i = 0; i < SW; i++) dp[i] = 0;
    int lastb = r; 
    for (int b = r; b <= 255; b += S) { int a = b + K0 + S*(K-1); if (a >= L) break; lastb = b;
      for (long i = 0; i < SW; i++) nd[i] = -1;
      int scor = 1;
      for (int j = 0; j < K; j++) { int ad = b + K0 + S*j; if (ad < 0 || ad >= L || BAD[ad]) scor = 0; }
      for (long s = 0; s < SW; s++) {
        if (dp[s] < 0) continue;
        unsigned acc = ACC0((unsigned)b); long t = s; int ok = 1;
        for (int j = 0; j < K-1; j++) { int ad = b+K0+S*j, ix = t&7; t >>= 3; if (ad<0 || ix>=NV[ad]) { ok=0; break; } acc = cz(acc, VAL[ad][ix]); }
        if (!ok) continue;
        for (int d = 0; d < NV[a]; d++) {
          unsigned rr = cz(acc, VAL[a][d]);
          int sc = dp[s] + ((scor && (int)(rr%256)==ROTL(b)) ? 1 : 0);
          long ns = (s >> 3) | ((long)d << (3*(K-2)));
          if (sc > nd[ns]) { nd[ns] = sc; par[(size_t)a*SW+ns] = (unsigned char)d; pst[(size_t)a*SW+ns] = (int)s; }
        }
      }
      memcpy(dp, nd, SW*sizeof(int));
    }
    int bestsc = -1; long bestst = 0;
    for (long s = 0; s < SW; s++) if (dp[s] > bestsc) { bestsc = dp[s]; bestst = s; }
    /* backtrack from b=lastb down to r step S */
    int a = lastb + K0 + S*(K-1);
    long st = bestst;
    while (a >= K0 + S*(K-1) && a < L) {
      int d = par[(size_t)a*SW+st]; int ps = pst[(size_t)a*SW+st];
      if (d >= 0 && d < NV[a]) ch[a] = VAL[a][d];
      st = ps;
      a -= S;
    }
    /* st now encodes choices for cells of window of b=r: unpack */
    { long t = st; for (int j = 0; j < K-1; j++) { int ad = r + K0 + S*j; int ix = t & 7; t >>= 3; if (ad >= 0 && ad < AMAX && ix < NV[ad]) ch[ad] = VAL[ad][ix]; } }
  }
  for (int a = 0; a < L; a++) { if (ch[a] < 33 || ch[a] > 126) ch[a] = NV[a] ? VAL[a][0] : 33; printf("%d %d\n", a, ch[a]); }
  return 0;
}
