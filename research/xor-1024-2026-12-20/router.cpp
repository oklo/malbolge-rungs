// Search for routes from the sixth table byte to the saved address.
#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <random>
#include <thread>
using namespace std;
int ops[] = {4, 5, 23, 39, 40, 62, 68, 81};
int byte_(int op, int pos) { return (op - pos + 94 * 2 - 33) % 94 + 33; }
int post[180], freecell[180], nf = 0;
atomic<int> counter;
int nstep, niter, nsamp;
void solve_route() {
  int p;
  while ((p = counter.fetch_add(1)) < (1 << nstep)) {
    int d[180], bestd[180] = {};
    // Work backwards from cell 42. Each bit of p selects MOVD (1) or
    // NOP (0), with the last instruction in bit 0. Free cells may take
    // any legal value in this relaxation. Their actual values must agree
    // across all paths, which we enforce in score().
    int ub = 0;
    bool poss[16][180] = {};
    poss[0][42] = true;
    for (int t = 0; t < nstep; t++) {
      for (int i = 34; i < 150; i++)
        if (p >> t & 1) {
          if (post[i] < 179)
            poss[t + 1][i] = poss[t][post[i] + 1];
          if (!post[i])
            for (int j = 0; j < 8; j++)
              poss[t + 1][i] |= poss[t][byte_(ops[j], i) + 1];
        } else
          poss[t + 1][i] = poss[t][i + 1];
    }
    for (int i = 34; i <= 127; i++)
      ub += poss[nstep][i];
    // The original compact construction already routes 62 values.
    if (ub < 62)
      continue;
    mt19937 rng(p + 3113);
    double best = -1;
    for (int s = 0; s < nsamp; s++) {
      for (int i = 0; i < 180; i++)
        d[i] = post[i] < 150 ? post[i] + 1 : 0;
      for (int j = 0; j < nf; j++)
        d[freecell[j]] = byte_(ops[rng() % 8], freecell[j]) + 1;
      int a[180] = {}, b[180] = {};
      // Count reachable starting cells. Break ties with the number of
      // intermediate cells that can also reach the target.
      auto score = [&]() {
        int *q = a, *r = b;
        fill_n(a, 155, 0);
        a[42] = 1;
        double v = 0;
        for (int t = 0; t < nstep; t++) {
          int ct = 0;
          if (p >> t & 1)
            for (int i = 34; i <= 145; i++)
              ct += r[i] = q[d[i]];
          else
            for (int i = 34; i <= 145; i++)
              ct += r[i] = q[i + 1];
          swap(q, r);
          if (t < nstep - 1)
            v = v * 0.4 + ct * 0.06;
        }
        int sc = 0;
        for (int i = 34; i <= 127; i++)
          sc += q[i];
        return sc + v * 0.025;
      };
      double cur = score();
      for (int k = 0; k < niter; k++) {
        int i = freecell[rng() % nf], old = d[i];
        d[i] = byte_(ops[rng() % 8], i) + 1;
        double v = score();
        if (v > best) {
          best = v;
          copy_n(d, 180, bestd);
        }
        if (v >= cur ||
            rng() < exp((v - cur) / (1.1 * (1. - double(k) / niter) + 0.006)) *
                        4294967296.)
          cur = v;
        else
          d[i] = old;
      }
    }

    char buf[400];
    int l = snprintf(buf, sizeof(buf), "%d %d %d %d ", int(best), ub, nstep, p);
    for (int i = 34; i <= 127; i++)
      l += snprintf(buf + l, sizeof(buf) - l, "%02x", max(0, bestd[i] - 1));
    puts(buf);
  }
}
int main(int argc, char **argv) {
  if (argc != 4) {
    fprintf(stderr,
            "usage: router steps iterations restarts < router-input.txt\n");
    return 1;
  }
  nstep = atoi(argv[1]);
  niter = atoi(argv[2]);
  nsamp = atoi(argv[3]);
  if (nstep < 1 || nstep > 15 || niter < 1 || niter > 10000000 || nsamp < 1 ||
      nsamp > 100000)
    return 1;
  int a, b, f;
  for (int j = 0; j < 128; j++) {
    if (scanf("%d%d%d", &a, &b, &f) != 3 || b < 0 || b > 59049)
      return 1;
    post[j] = b;
    if (f && j >= 34) {
      freecell[nf++] = j;
      post[j] = 0;
    }
  }
  if (!nf)
    return 1;
  for (int j = 128; j < 180; j++)
    post[j] = 59049;
  thread t[12];
  for (auto &x : t)
    x = thread(solve_route);
  for (auto &x : t)
    x.join();
}
