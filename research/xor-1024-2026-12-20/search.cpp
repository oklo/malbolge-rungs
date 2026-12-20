// Search seven-pass schedules by propagating reachable four-byte overlaps.
// Masks and 244+3b layout from Astra, public second starting schedule from
// Fable.
#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <random>
#include <thread>
#include <vector>
using namespace std;
constexpr int ops[8] = {4, 5, 23, 39, 40, 62, 68, 81};
int val(int p, int i) { return (ops[i] + 9400 - 33 - p) % 94 + 33; }
int cv(int a, int d) {
  int v = 0;
  for (int p = 1; p <= 19683; p *= 3) {
    v += ("100102221"[3 * (d % 3) + a % 3] - '0') * p;
    a /= 3;
    d /= 3;
  }
  return v;
}
using U = uint64_t;
using S = array<int, 7>;
int vals[256][7][8], allow[94], inputs[257][4096], nstart[257];
U hits[256][59049];
uint16_t cr[243 * 256];
int rot(int v) { return v / 3 + 19683 * (v % 3); }
inline int c(int a, int d) {
  return cr[(a % 243) * 256 + d % 243] + 243 * cr[(a / 243) * 256 + d / 243];
}
bool init(const char *fn) {
  FILE *f = fopen(fn, "r");
  if (!f)
    return false;
  for (int i = 0; i < 94; i++)
    if (fscanf(f, "%d", allow + i) != 1 || allow[i] < 1 || allow[i] > 255) {
      fclose(f);
      return false;
    }
  fclose(f);
  for (int a = 0; a < 243; a++)
    for (int b = 0; b < 243; b++)
      cr[a * 256 + b] = cv(a, b) % 243;
  for (int b = 0; b < 256; b++) {
    int w = 244 + 3 * b;
    for (int i = 0; i < 7; i++)
      for (int j = 0; j < 8; j++)
        vals[b][i][j] = val(w + i, j);
    for (int s = 0; s < 4096; s++)
      if (!b || ((allow[(w + 2) % 94] >> (s / 8 % 8)) & 1))
        inputs[b][nstart[b]++] = s;
    // Bit 8*j+k says that the two final CRAZY instructions using
    // choices j and k give the correct byte for this input and A.
    for (int a = 0; a < 59049; a++) {
      U mask = 0;
      for (int j = 0; j < 8; j++)
        if (allow[(w + 5) % 94] >> j & 1) {
          int aa = c(a, vals[b][5][j]);
          for (int k = 0; k < 8; k++)
            if ((c(aa, vals[b][6][k]) & 255) == (b ^ 81))
              mask |= 1ULL << (8 * j + k);
        }
      hits[b][a] = mask;
    }
  }
  return true;
}
struct Step {
  int id;
  bool rot;
};
struct Evaluation {
  int seen[4096] = {}, a1[4096], a2[4096], seq = 0;
  int run(const S &m, int cutoff) {
    Step actions[35];
    int n = 0;
    for (int mask : m)
      for (int i = 0; i < 5; i++)
        if (!(mask >> (i + 5) & 1))
          actions[n++] = {i, bool(mask >> i & 1)};
    int fail = 0;
    int *cur = a1, *nxt = a2, ct = 0;
    for (int b = 0; b < 256; b++) {
      // An empty layer proves failure for this schedule. Restart from
      // legal states to rank near misses. A score of 256 never restarts.
      int *src = ct ? cur : inputs[b];
      int count = ct ? ct : nstart[b];
      int size = 0;
      seq++;
      auto &v = vals[b];
      for (int l = 0; l < count; l++) {
        int s = src[l];
        int m0 = v[0][s / 512], m1 = v[1][s / 64 % 8], m2 = v[2][s / 8 % 8],
            m3 = v[3][s % 8];
        for (int r = 0; r < 8; r++) {
          int a = 3 * b + 243, f[5] = {m0, m1, m2, m3, v[4][r]};
          for (int j = 0; j < n; j++) {
            int &x = f[actions[j].id];
            a = x = actions[j].rot ? rot(x) : c(a, x);
          }
          U bits = hits[b][a];
          while (bits) {
            int i = __builtin_ctzll(bits);
            bits &= bits - 1;
            // Keep the last four of the seven cells for input b+1.
            int k = (s % 8) * 512 + r * 64 + i;
            if (seen[k] != seq) {
              seen[k] = seq;
              nxt[size++] = k;
            }
          }
        }
      }
      if (!size && ++fail > cutoff)
        return 256 - fail;
      swap(cur, nxt);
      ct = size;
    }
    return 256 - fail;
  }
};
atomic<bool> done = false;
atomic<int> evals = 0, bestscore = 0;
int norm(int m) { return m & ~((m >> 5) & 31); }
void record(S m, int sc) {
  ++evals;
  if (sc < 253 && sc <= bestscore)
    return;
  int old = bestscore.load();
  while (sc > old && !bestscore.compare_exchange_weak(old, sc)) {
  }
  char line[256];
  snprintf(line, sizeof(line), "%d %d,%d,%d,%d,%d,%d,%d %d", sc, m[0], m[1],
           m[2], m[3], m[4], m[5], m[6], evals.load());
  puts(line);
  fflush(stdout);
  if (sc == 256)
    done = true;
}
S starter[] = {{299, 392, 145, 338, 16, 86, 70},
               {386, 80, 146, 278, 272, 20, 7},
               {299, 392, 145, 414, 16, 86, 70},
               {299, 392, 145, 414, 338, 16, 70},
               {386, 80, 108, 146, 272, 20, 7}};
void worker(int id, int tries) {
  mt19937 rng(112312 + id);
  Evaluation engine;
  S m = starter[id % 5];
  for (int &x : m)
    x = norm(x);
  int score = engine.run(m, 256);
  record(m, score);
  int best = score;
  S peak = m;
  for (int i = 1; i <= tries && !done; i++) {
    S next = m;
    if (rng() % 10 == 0)
      next = peak;
    for (int a = 1 + (rng() % 2) * (rng() % 5); a > 0; a--) {
      int j = rng() % 7, p = rng() % 5, t = rng() % 3;
      next[j] = norm((next[j] & ~(33 << p)) | ((t == 1   ? 1
                                                : t == 2 ? 32
                                                         : 0)
                                               << p));
    }
    if (rng() % 8 == 0)
      next[rng() % 7] = norm(rng() % 1024);
    if (next == m)
      continue;
    double temp = .65 + 1.3 * (1. - (i % 200) / 200.);
    int lim =
        256 - score + min(6, int(-temp * log((rng() + 1.) / 4294967297.)));
    int sc = engine.run(next, lim);
    if (sc < 256 - lim)
      continue;
    record(next, sc);
    if (sc > best) {
      best = sc;
      peak = next;
    }
    if (sc >= 256 - lim) {
      score = sc;
      m = next;
    }
    if (i % 200 == 0) {
      m = peak;
      score = best;
    }
  }
}
int main(int argc, char **argv) {

  if (argc != 4) {
    fprintf(stderr, "usage: search allowed.txt threads proposals_per_thread\n");
    return 1;
  }
  int threads = atoi(argv[2]), proposals = atoi(argv[3]);
  if (threads < 1 || threads > 256 || proposals < 1 || proposals > 1000000 ||
      !init(argv[1]))
    return 1;
  vector<thread> jobs;
  for (int j = 0; j < threads; j++)
    jobs.emplace_back(worker, j, proposals);
  for (auto &t : jobs)
    t.join();
  fprintf(stderr, "accepted including seeds %d\n", evals.load());
  return done ? 0 : 2;
}
