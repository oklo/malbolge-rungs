//! Static leaderboard-site generator.
//!
//! `malbolge-rungs site --out <dir>` renders the leaderboard as a small static
//! website: one ranked curriculum with explicit evidence scope plus one detail page per rung. Solved rungs additionally show the
//! winning program, granular solver attribution, the program hash, and a
//! verification transcript.
//!
//! The transcript is not copied from the leaderboard record — it is produced by
//! actually re-running every claimed solution on the native VM during
//! generation. If any claimed solution fails, generation fails, so a deployed
//! site can never publish a claim the native evaluator did not just confirm.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};

use crate::attempts::{load_attempts, AttemptRecord};
use crate::leaderboard::{load_leaderboard, LeaderboardRecord, Status};
use crate::registry::find_rung;
use crate::types::Rung;
use crate::verify::{verify_rung, VerifyOutcome};

mod open;

const REPO_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const REPO_URL: &str = "https://github.com/oklo/malbolge-rungs";

// Design tokens mirror the oklo.org theme (wp-content/themes/oklo/style.css)
// so the board reads as native when embedded at oklo.org/malbolge/. The
// prefers-color-scheme block must stay in sync with the theme's, or the
// iframe clashes for dark-mode visitors.
const CSS: &str = r#"
:root {
  --bg: #ffffff; --text: #1c1e21; --text-soft: #55595f; --faint: #a5a29c;
  --rule: #e3e1dc; --accent: #b8481c; --accent-hover: #8f3411;
  --code-bg: #f4f2ee; --solved: #7d6f5b; --amber: #a06a12;
  --serif: "Charter", "Bitstream Charter", "Sitka Text", Cambria, Georgia, serif;
  --sans: -apple-system, BlinkMacSystemFont, "Segoe UI", "Helvetica Neue", Arial, sans-serif;
  --mono: ui-monospace, "SF Mono", Menlo, Consolas, monospace;
}
@media (prefers-color-scheme: dark) {
  :root {
    --bg: #101214; --text: #d6d3cd; --text-soft: #8f8d88; --faint: #6d6b66;
    --rule: #2a2d31; --accent: #e06a35; --accent-hover: #f08a55;
    --code-bg: #1a1d20; --solved: #d6c5ac; --amber: #d4a017;
  }
}
* { box-sizing: border-box; }
body {
  margin: 2.5rem auto 4rem; padding: 0 1.5rem; max-width: 66rem;
  background: var(--bg); color: var(--text);
  font-family: var(--serif); font-size: 1rem; line-height: 1.6;
  text-rendering: optimizeLegibility; font-kerning: normal;
}
a { color: var(--accent); text-decoration: none; }
a:hover { color: var(--accent-hover); text-decoration: underline;
          text-underline-offset: .15em; }
h1 {
  font-family: var(--serif); font-size: 1.55rem; font-weight: 700;
  letter-spacing: -0.01em; margin: 0 0 .4rem;
}
h1.board-title {
  /* mirrors the oklo theme's .entry-title, in the reading column */
  font-size: 1.6rem; line-height: 1.2; max-width: 45rem; margin: 0 auto 1.1rem;
}
img.hero {
  display: block; width: 100%; max-width: 45rem; height: auto;
  border: 1px solid var(--rule); border-radius: 6px; margin: .6rem auto 1.6rem;
}
p.intro {
  font-size: 1rem; line-height: 1.65; max-width: 45rem;
  margin: 0 auto 1.2rem;
}
h2 {
  font-family: var(--sans); font-size: .8rem; font-weight: 600;
  margin: 2.4rem 0 .7rem; text-transform: uppercase;
  letter-spacing: .08em; color: var(--text-soft);
}
.sub {
  color: var(--text-soft); max-width: 45rem; margin: 0 auto 2.2rem;
  font-size: .95rem; line-height: 1.6;
}
/* The index "Attempt a rung." line reads as a continuation of the intro, so it
   takes the intro's size (oklo.org blog body copy), not the small subtitle. */
.sub.lead { font-size: 1rem; line-height: 1.65; }
table { border-collapse: collapse; width: 100%; }
th {
  text-align: left; font-family: var(--sans); font-weight: 600;
  font-size: .68rem; text-transform: uppercase; letter-spacing: .06em;
  color: var(--text-soft); padding: .35em .75em .45em 0;
  border-bottom: 1px solid var(--rule); white-space: nowrap;
}
td {
  font-family: var(--mono); font-size: .78rem;
  padding: .4em .75em .4em 0; border-bottom: 1px solid var(--rule);
  vertical-align: baseline; white-space: nowrap;
}
td.note { color: var(--text-soft); }
td.note .txt {
  display: inline-block; max-width: 11rem; overflow: hidden;
  text-overflow: ellipsis; white-space: nowrap; vertical-align: bottom;
}
td.num { text-align: right; font-variant-numeric: tabular-nums; }
th.num { text-align: right; }
.solved { color: var(--solved); }
.open { color: var(--faint); }
.unverified { color: var(--amber); }
.dim { color: var(--faint); }
p.long { max-width: 45rem; margin: 0 0 1.25em; }
ol.long { max-width: 45rem; margin: 0 0 1.25em; padding-left: 1.5em; }
ol.long li { margin-bottom: .45em; }
code {
  font-family: var(--mono); font-size: .8em;
  background: var(--code-bg); padding: .12em .32em; border-radius: 3px;
}
pre code { font-size: 1em; padding: 0; background: none; }
pre {
  font-family: var(--mono); background: var(--code-bg);
  padding: 1.1em 1.3em; border-radius: 6px; overflow-x: auto;
  white-space: pre-wrap; word-break: break-all;
  font-size: .78rem; line-height: 1.5;
}
/* Grid rather than a floated fixed-width term column. Submitted manifest keys
   are arbitrary identifiers — one_byte_delta_from_prior_art, scoring_note — and
   a float at width 11rem wrapped them onto a second line while the value stayed
   pinned at margin-left 11.5rem, so the sans key overlapped the serif value.
   Each pair now gets its own row and both sides wrap independently. */
dl {
  margin: 0; font-size: .95rem;
  display: grid; grid-template-columns: minmax(0, 13rem) minmax(0, 1fr);
  column-gap: 1.25rem; row-gap: .35rem; align-items: baseline;
}
dt {
  font-family: var(--sans); font-size: .72rem; text-transform: uppercase;
  letter-spacing: .06em; color: var(--text-soft);
  overflow-wrap: anywhere;
}
dd { margin: 0; overflow-wrap: anywhere; }
@media (max-width: 44rem) {
  /* One column: a 13rem term column leaves too little for the value. */
  dl { grid-template-columns: minmax(0, 1fr); row-gap: 0; }
  dd { margin: 0 0 .7rem; }
}
footer {
  margin-top: 3.5rem; padding-top: 1.1rem; border-top: 1px solid var(--rule);
  font-family: var(--sans); font-size: .8rem; color: var(--text-soft);
}
footer a { color: inherit; }
footer a:hover { color: var(--accent); }
p.back {
  font-family: var(--sans); font-size: .78rem; letter-spacing: .08em;
  text-transform: uppercase; margin: 0 0 1.2rem;
  position: sticky; top: 0; z-index: 10;
  background: var(--bg); padding: .7rem 0 .55rem;
}
p.back a { color: var(--text-soft); }
p.back a:hover { color: var(--accent); }
@media (max-width: 44rem) {
  body { margin-top: 1.5rem; }
  h1.board-title { font-size: 1.3rem; }
  td.note .txt { max-width: 7rem; }
}
"#;

/// "1 case" / "3 cases" — the site never prints "case(s)".
fn plural(n: u64, word: &str) -> String {
    if n == 1 {
        format!("{n} {word}")
    } else {
        format!("{n} {word}s")
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A URL safe to place in an `href`. Submitted attribution URLs
/// (`solver.harness_url`) reach the rendered page; HTML-escaping alone does
/// not stop a `javascript:` scheme, which would execute on click. Only https
/// URLs pass (every legitimate harness home is https); anything else yields
/// `None` and the link is dropped.
fn safe_url(url: &str) -> Option<String> {
    if url
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("https://")
    {
        Some(esc(url))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::safe_url;

    #[test]
    fn index_keeps_every_rank_visible_and_escapes_contributor_text() {
        let mut records = crate::leaderboard::load_leaderboard();
        records
            .iter_mut()
            .find_map(|r| r.solver.as_mut())
            .unwrap()
            .display = "<script>alert(1)</script>".into();
        let html = super::index_body(&records, &[], &Default::default(), "test");
        assert_eq!(html.matches("class=\"rung-row\"").count(), records.len());
        assert_eq!(html.matches("class=\"difficulty-group\"").count(), 6);
        assert!(!html.contains("lvl-toggle"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("Look up 20 two-byte answers"));
        assert!(html.contains("256 tests"));
        assert!(html.contains("evaluate.html"));
    }

    #[test]
    fn safe_url_allows_only_https() {
        assert!(safe_url("https://github.com/oklo").is_some());
        assert!(safe_url("  https://x.io").is_some()); // leading space tolerated
        for bad in [
            "javascript:alert(1)",
            "http://example.com", // non-TLS dropped
            "data:text/html,<script>x",
            "vbscript:x",
            "HTTPS\u{0009}://x", // tab-obfuscated scheme
            "",
        ] {
            assert!(safe_url(bad).is_none(), "{bad:?} must be dropped");
        }
    }
}

fn page(title: &str, depth: usize, body: &str) -> String {
    // The board is embedded in an iframe at oklo.org/malbolge/, and external
    // hosts (github.com) refuse to render inside a frame. Absolute links open
    // in a new tab; relative (internal) links keep navigating the frame.
    let body = body.replace(
        "<a href=\"https://",
        "<a target=\"_blank\" rel=\"noopener\" href=\"https://",
    );
    // Subpages get a minimal way back to the board; the index stays clean.
    let back = if title == "open problems" {
        r#"<p class="back"><a href="index.html">← All problems</a> · <a id="outside" hidden href="https://oklo.github.io/malbolge-rungs/open.html" target="_blank" rel="noopener">Open in a new tab ↗</a></p>"#.into()
    } else if title != "the malbolge board" {
        format!(
            "<p class=\"back\"><a href=\"{}index.html\">&larr; board</a></p>\n",
            "../".repeat(depth)
        )
    } else {
        String::new()
    };
    let back = if depth == 1 {
        format!(
            "{back}<script>{}</script>",
            include_str!("../../../assets/back.js")
        )
    } else {
        back
    };
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{}</title>\n<meta name=\"description\" content=\"Try writing a program in Malbolge, a language whose instructions change as they run. Read the programs and see which problems are still open.\">\n<style>{}\n{}</style>\n</head>\n<body>\n{}{}\n</body>\n</html>\n",
        esc(title),
        CSS,
        include_str!("../../../assets/board.css"),
        back,
        body
    )
}

struct SolvedEntry {
    program: Vec<u8>,
    outcome: VerifyOutcome,
}

/// Generate the static site. Fails if any claimed solution does not re-verify.
pub fn generate_site(out_dir: &Path, epochs: u32) -> Result<()> {
    let records = load_leaderboard();

    // Re-verify every solved record first; refuse to render a site that would
    // publish an unverified claim.
    let mut solved: Vec<(String, SolvedEntry)> = Vec::new();
    for record in &records {
        if record.status != Status::Solved {
            continue;
        }
        let program_rel = record
            .best_program
            .clone()
            .with_context(|| format!("{}: solved record without best_program", record.rung_id))?;
        let rung = find_rung(&record.rung_id)
            .with_context(|| format!("{}: rung not in registry", record.rung_id))?;
        // Symlink-safe: the program bytes are rendered into the published page,
        // so a committed symlink must not be able to point outside the repo.
        let safe_path = crate::fspath::resolve_within_repo(Path::new(REPO_ROOT), &program_rel)
            .map_err(|e| anyhow::anyhow!("{}: {e}", record.rung_id))?;
        let program = std::fs::read(&safe_path)
            .with_context(|| format!("{}: reading {program_rel}", record.rung_id))?;
        // Never publish on fewer epochs than the rung's family needs. The
        // flat count applied here was 3, while the board's own instructions tell
        // submitters to run 5 on transform and hash rungs — so the gate was
        // weaker than the advice it prints, and a seed-dependent claim could
        // pass one draw and publish.
        let epochs = epochs.max(crate::admit::epochs_for(&rung));
        let outcome = verify_rung(&rung, &program, epochs);
        if !outcome.passed {
            let reason = outcome
                .epochs
                .iter()
                .find_map(|e| e.failure.clone())
                .unwrap_or_else(|| "failed".to_string());
            bail!(
                "refusing to generate site: {} ({program_rel}) no longer verifies: {reason}",
                record.rung_id
            );
        }
        solved.push((record.rung_id.clone(), SolvedEntry { program, outcome }));
    }

    std::fs::create_dir_all(out_dir.join("s"))?;
    let generated = build_stamp();
    let mut attempts = load_attempts();
    // Attach what our own verifier observes for each claimed candidate; the
    // API, every score aggregate, and each rendered "best" below draw on
    // these, never on the records' claimed counts.
    crate::attempts::attach_observed(&mut attempts);
    write_api(out_dir, &generated, &attempts)?;
    std::fs::copy(
        PathBuf::from(REPO_ROOT).join("assets/malbolge.jpg"),
        out_dir.join("malbolge.jpg"),
    )
    .context("copying assets/malbolge.jpg")?;

    let aggregates = crate::stats::compute_aggregates(&attempts);
    // Lowest-ranked open rung — records arrive sorted by rank.
    let lowest_open = records
        .iter()
        .find(|r| r.status == Status::Open)
        .map(|r| r.rung_id.clone());
    std::fs::write(
        out_dir.join("llms.txt"),
        llms_txt(records.len(), solved.len(), lowest_open.as_deref()),
    )?;
    std::fs::write(
        out_dir.join("index.html"),
        page(
            "the malbolge board",
            0,
            &index_body(&records, &solved, &aggregates, &generated),
        ),
    )?;
    std::fs::write(
        out_dir.join("attempt.html"),
        page("try a problem", 0, &attempt_body(&generated)),
    )?;
    std::fs::write(
        out_dir.join("open.html"),
        page("open problems", 0, &open::open_body(&records, &aggregates)),
    )?;
    let experiments = include_str!("../../../assets/experiments.html")
        .replace("<!--xor-progress-->", &open::xor_progress(&attempts));
    for (file, title, body) in [
        ("experiments.html", "extra tests", experiments.as_str()),
        (
            "methodology.html",
            "how scoring works",
            include_str!("../../../assets/methodology.html"),
        ),
        (
            "evaluate.html",
            "comparing AI models",
            include_str!("../../../assets/evaluate.html"),
        ),
    ] {
        std::fs::write(out_dir.join(file), page(title, 0, body))?;
    }
    for record in &records {
        let rung = find_rung(&record.rung_id)
            .with_context(|| format!("{}: rung not in registry", record.rung_id))?;
        let entry = solved
            .iter()
            .find(|(id, _)| *id == record.rung_id)
            .map(|(_, e)| e);
        let rung_attempts: Vec<&AttemptRecord> = attempts
            .iter()
            .filter(|a| a.rung_id == record.rung_id)
            .collect();
        let agg = aggregates.get(&record.rung_id);
        // A rung can be solved by a program submitted for a different rung — an
        // incidental pass. Nothing then names this rung as its rung_id, so the
        // attempts section is empty and the page shows a solve with no visible
        // provenance. Find the record that owns the winning program.
        let origin: Option<&AttemptRecord> = record.best_program.as_deref().and_then(|prog| {
            attempts.iter().find(|a| {
                a.rung_id != record.rung_id
                    && a.best_candidate.as_ref().is_some_and(|c| c.program == prog)
            })
        });
        std::fs::write(
            out_dir.join("s").join(format!("{}.html", record.rung_id)),
            page(
                &record.rung_id,
                1,
                &detail_body(
                    record,
                    &rung,
                    entry,
                    &rung_attempts,
                    origin,
                    agg,
                    &generated,
                ),
            ),
        )?;
    }
    println!(
        "site: {} rungs, {} solved (all re-verified natively) -> {}",
        records.len(),
        solved.len(),
        out_dir.display()
    );
    Ok(())
}

fn llms_txt(total_rungs: usize, solved: usize, lowest_open: Option<&str>) -> String {
    let open = total_rungs.saturating_sub(solved);
    let first = lowest_open.unwrap_or("all solved");
    let mut text = format!(
        r#"# The Malbolge Board

Each problem on the board is called a rung. There are {total_rungs} problems, {solved} solved and {open} open.
The first open problem is {first}. Pick any open problem.
Read the earlier attempts and credit the work you use.

## Run a program

Install Rust and Git, then run these commands.

    git clone https://github.com/oklo/malbolge-rungs
    cd malbolge-rungs
    cargo build --release --locked
    B=./target/release/malbolge-rungs
    $B registry list
    $B registry show --rung {first}

Save your Malbolge source in candidate.mal. Check it on the required inputs.

    $B verify --rung {first} --program candidate.mal --json

The verify command runs the program on your computer, compares each answer with
the expected bytes, checks that the program stops, and applies the problem's
limits. Exit code 0 means it passed. See docs/classic-malbolge-51-v0.md for
the instruction table. Use execute to try an input you choose.

    $B execute --program candidate.mal --input-hex 41

## Open problems

"#
    );
    let ladder = crate::ladder::load_ladder();
    for rec in load_leaderboard()
        .iter()
        .filter(|r| r.status == Status::Open)
    {
        let p = ladder
            .rungs
            .iter()
            .find(|p| p.rung_id == rec.rung_id)
            .expect("placement");
        let r = find_rung(&rec.rung_id).expect("registered problem");
        let _ = writeln!(
            text,
            "* #{} {} ({})\n  {}\n  Up to {} source bytes and {} steps per input. {}",
            rec.rank.unwrap_or_default(),
            p.title,
            r.id,
            p.summary,
            r.max_program_len,
            r.max_steps_per_case,
            crate::ladder::evidence(&r).detail
        );
    }
    text.push_str(include_str!("../../../assets/agent-notes.txt"));
    text
}

fn write_api(out_dir: &Path, generated: &str, attempts: &[AttemptRecord]) -> Result<()> {
    let api = out_dir.join("api");
    std::fs::create_dir_all(&api)?;
    let root = PathBuf::from(REPO_ROOT);

    std::fs::copy(
        root.join("crates/harness/registry.json"),
        api.join("registry.json"),
    )?;
    std::fs::copy(
        root.join("leaderboard/leaderboard.json"),
        api.join("leaderboard.json"),
    )?;

    let ladder = crate::ladder::load_ladder();
    let records = load_leaderboard();
    let placements: Vec<_> = records
        .iter()
        .map(|record| {
            let rung = find_rung(&record.rung_id).expect("registry rung");
            let placement = ladder
                .rungs
                .iter()
                .find(|p| p.rung_id == record.rung_id)
                .expect("placement");
            serde_json::json!({"rank": record.rank, "placement": placement,
            "verification": crate::ladder::evidence(&rung),
            "examples":crate::ladder::examples(&rung),
            "verify":format!("./target/release/malbolge-rungs verify --rung {} --program candidate.mal --json",rung.id),
            "rung_digest": crate::attempts::rung_digest(&record.rung_id)})
        })
        .collect();
    std::fs::write(
        api.join("ladder.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "schema": ladder.schema, "revision": ladder.revision, "generated": generated,
            "ordering": ladder.ordering, "bands": ladder.bands, "rungs": placements
        }))?,
    )?;

    // Serialize the parsed AttemptRecord structs (the public DTO), not the raw
    // files: only known fields are emitted, so an unknown field in a submitted
    // record cannot pass through into the API. The caller attached `observed`
    // scores, so claimed and observed counts travel side by side, labeled.
    std::fs::write(
        api.join("attempts.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "schema": "malbolge-rungs.attempts-index.v1",
            "generated": generated,
            "note": "best_candidate contains the submitted score. observed records our check under today’s rules. replay.rejected explains why a program could not run. We exclude these programs from best scores.",
            "attempts": attempts,
        }))?,
    )?;

    let feasibility: Vec<serde_json::Value> = crate::registry::load_registry()
        .iter()
        .filter(|r| !r.finite_map_inputs.is_empty())
        .map(|r| {
            let rep = crate::dispatch::feasibility(&r.finite_map_inputs);
            serde_json::json!({
                "rung_id": r.id,
                "report": rep,
                "difficulty_class": rep.difficulty_class(),
            })
        })
        .collect();
    std::fs::write(
        api.join("feasibility.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "schema": "malbolge-rungs.feasibility-index.v1",
            "generated": generated,
            "rungs": feasibility,
        }))?,
    )?;

    let aggregates = crate::stats::compute_aggregates(attempts);
    std::fs::write(
        api.join("attempt-stats.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "schema": "malbolge-rungs.attempt-stats.v1",
            "generated": generated,
            "note": "Counts include submitted attempts. Scores exclude programs that failed to load.",
            "total_attempts": crate::stats::total_attempts(&aggregates),
            "rungs": aggregates,
        }))?,
    )?;

    std::fs::write(
        api.join("stream-examples.json"),
        serde_json::to_string_pretty(&crate::experiments::stream_examples())?,
    )?;
    let lowest_open = crate::leaderboard::load_leaderboard()
        .iter()
        .find(|r| r.status == crate::leaderboard::Status::Open)
        .map(|r| r.rung_id.clone());
    std::fs::write(
        api.join("index.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "schema": "malbolge-rungs.api-index.v1",
            "generated": generated,
            "for_agents": "https://oklo.github.io/malbolge-rungs/llms.txt",
            "the_one_rule": "Run the verify command on your computer. It runs your program on the required inputs and returns exit code 0 when the program passes.",
            "lowest_open_rung": lowest_open,
            "quickstart": [
                "git clone https://github.com/oklo/malbolge-rungs && cd malbolge-rungs",
                "cargo build --release",
                "./target/release/malbolge-rungs registry show --rung <id>",
                "printf '%s' 'YOUR_PROGRAM' > cand.mal",
                "./target/release/malbolge-rungs verify --rung <id> --program cand.mal --verbose",
            ],
            "endpoints": {
                "practice_streams": "stream-examples.json",
                "registry": "registry.json",
                "ladder": "ladder.json",
                "leaderboard": "leaderboard.json",
                "attempts": "attempts.json",
                "attempt_stats": "attempt-stats.json",
                "feasibility": "feasibility.json",
            },
            "trace_intake": crate::trace::INTAKE_URL,
            "docs": "https://oklo.github.io/malbolge-rungs/attempt.html",
        }))?,
    )?;
    Ok(())
}

fn build_stamp() -> String {
    // RFC-3339 UTC without pulling in a time dependency.
    let out = std::process::Command::new("date")
        .args(["-u", "+%Y-%m-%d %H:%M UTC"])
        .output();
    let when = out
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    match std::env::var("GITHUB_SHA") {
        Ok(sha) => format!("{when} · {}", &sha[..sha.len().min(12)]),
        Err(_) => when,
    }
}

fn status_cell(record: &LeaderboardRecord) -> &'static str {
    match record.status {
        Status::Solved => "<span class=\"solved\">● solved</span>",
        Status::Open => "<span class=\"open\">○ open</span>",
        Status::Unverified => "<span class=\"unverified\">◐ unverified</span>",
    }
}

// The first examples are credited to the program itself in the historical
// records. Keep the original fields in the API and explain them to readers.
fn credit(s: &crate::leaderboard::Solver) -> String {
    if s.kind.as_deref() == Some("canonical") {
        let name = s.display.strip_suffix(" (canonical)").unwrap_or(&s.display);
        return format!("{} (example program)", esc(name));
    }
    esc(&s.display)
}

fn index_body(
    records: &[LeaderboardRecord],
    solved: &[(String, SolvedEntry)],
    aggregates: &std::collections::BTreeMap<String, crate::stats::RungAggregate>,
    generated: &str,
) -> String {
    let ladder = crate::ladder::load_ladder();
    let mut b = String::new();
    let open = records.iter().filter(|r| r.status == Status::Open).count();
    let _ = write!(
        b,
        r##"<main>
<header class="board-header">
<div><h1 class="board-title">The Malbolge Board</h1>
<p class="board-intro">In Malbolge, an instruction changes after the computer runs it. By the time a loop comes around again, the program has rewritten part of itself.</p>
<p class="board-deck">What can you get a machine like that to do?</p></div>
<img class="board-art" src="malbolge.jpg" alt="An engraving of a figure watching over an arena" width="150" height="150">
</header>
<nav class="primary-nav" aria-label="Board"><a class="action" href="open.html">{open} open problems</a><a href="attempt.html">Try one yourself</a><a href="experiments.html">Extra tests</a><a href="methodology.html">How scoring works</a><a href="evaluate.html">Comparing AI models</a><a id="outside" hidden target="_blank" rel="noopener" href="https://oklo.github.io/malbolge-rungs/">Open in a new tab ↗</a></nav>
<section class="story">
<h2>Three answers short</h2>
<p>In September 2026, two AI coding agents, Astra and Fable, took on <a href="s/L2.X1024.xor-1-len1024.html">problem #33</a>. The program had to read a number from 0 to 255, flip three of its bits and print the result. Astra got 252 of the 256 answers right. Fable got 253.</p>
<p>In December, Codex found a way to get <a href="{REPO_URL}/blob/main/docs/attempts/2026-12-20-gpt-6-codex-xor-1-len1024.md">all 256</a>. Its program was exactly the same length as Fable’s, 1,016 bytes. <a href="s/L2.X512.xor-1-len512.html">Can it be done in 512?</a></p>
</section>
<h2 class="list-title">All {} problems <span>{} solved</span></h2>
<p class="reading-guide">We call each problem a rung. The numbers suggest an order to try them in. You can start anywhere and use anything you learn from earlier attempts.</p>
<nav class="band-nav" aria-label="Jump to a group">"##,
        records.len(),
        solved.len()
    );
    for band in &ladder.bands {
        let _ = write!(
            b,
            "<a href=\"#band-{}\"><span>{}</span> {}</a>",
            esc(&band.id),
            esc(&band.number),
            esc(&band.title)
        );
    }
    let _ = write!(b, "</nav><div class=\"board-controls\" hidden><label for=\"rung-search\">Find a problem</label> <input id=\"rung-search\" type=\"search\" placeholder=\"Name, model or #34\"><button id=\"open-filter\" type=\"button\" aria-pressed=\"false\">Open only</button><span id=\"filter-count\" aria-live=\"polite\"></span></div>");
    let _ = write!(b, "<table class=\"ladder\"><caption class=\"sr-only\">Malbolge problems</caption><thead><tr><th scope=\"col\">Rank</th><th scope=\"col\">Challenge</th><th scope=\"col\">Result</th><th scope=\"col\">Tests</th><th scope=\"col\">Solved by</th><th scope=\"col\">Bytes / limit</th></tr></thead>");
    for band in &ladder.bands {
        let _ = write!(b, "<tbody id=\"band-{}\" class=\"difficulty-group\"><tr class=\"band-heading\"><th colspan=\"6\" scope=\"rowgroup\"><span class=\"band-number\">{}</span> {}<small>{}</small></th></tr>", esc(&band.id), esc(&band.number), esc(&band.title), esc(&band.description));
        for record in records {
            let p = ladder
                .rungs
                .iter()
                .find(|p| p.rung_id == record.rung_id)
                .expect("rung presentation");
            if p.band != band.id {
                continue;
            }
            let rung = find_rung(&record.rung_id).expect("registry rung");
            let ev = crate::ladder::evidence(&rung);
            let entry = solved
                .iter()
                .find(|(id, _)| *id == record.rung_id)
                .map(|(_, e)| e);
            let bytes = entry
                .map(|e| e.program.len().to_string())
                .unwrap_or_else(|| "—".into());
            let link = format!("s/{}.html", esc(&record.rung_id));
            let result = if record.status == Status::Solved {
                let extra = if rung.is_coverage() {
                    entry
                        .and_then(|e| e.outcome.epochs.first())
                        .map(|e| {
                            format!(
                                "<small>{}/256 correct · {} required</small>",
                                e.correct_cases,
                                rung.required_correct()
                            )
                        })
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                format!("<span class=\"status solved\">Solved</span>{extra}")
            } else {
                let extra = open::best(aggregates.get(&record.rung_id));
                format!("{}<small>{}</small>", status_cell(record), esc(&extra))
            };
            let solver = record
                .solver
                .as_ref()
                .map(|s| {
                    format!(
                        "<a href=\"{link}#solver\">{}</a>{}",
                        credit(s),
                        record
                            .date
                            .as_ref()
                            .map(|d| format!("<small>{}</small>", esc(d)))
                            .unwrap_or_default()
                    )
                })
                .unwrap_or_else(|| "—".into());
            let shared = record.best_program.as_ref().is_some_and(|prog| {
                records.iter().any(|other| {
                    other.rung_id != record.rung_id && other.best_program.as_ref() == Some(prog)
                })
            });
            let att = aggregates
                .get(&record.rung_id)
                .map(|a| a.attempts)
                .unwrap_or(0);
            let _ = write!(b, "<tr class=\"rung-row\" data-rank=\"{}\" data-open=\"{}\" data-id=\"{}\"><td class=\"rank\">{:02}</td><th scope=\"row\" class=\"challenge\"><a href=\"{link}\">{}</a><small>{}</small><span class=\"row-meta\">{}{}{}</span></th><td class=\"result\">{result}</td><td class=\"scope\"><a href=\"{link}#evidence\">{}</a></td><td class=\"credit\">{solver}</td><td class=\"code-size\">{bytes}<small>/ {} bytes</small></td></tr>", record.rank.unwrap_or_default(), record.status == Status::Open, esc(&record.rung_id), record.rank.unwrap_or(0), esc(&p.title), esc(&p.summary), if shared { "Used for several problems" } else { "" }, if shared && att>0 { " · " } else { "" }, if att > 0 { format!("<a href=\"{link}#attempts\">{}</a>",plural(att,"attempt")) } else { String::new() }, esc(&ev.label), rung.max_program_len);
        }
        let _ = write!(b, "</tbody>");
    }
    let _ = write!(
        b,
        r#"</table><p id="no-results" hidden>No matches. Clear the search or turn off “Open only”.</p>
<footer>Each time we publish the board, we run every winning program again.
<br><a href="{REPO_URL}">Source code</a> · <a href="api/index.json">Download the data</a> · <a href="llms.txt">Instructions for AI agents</a> · Updated {}</footer></main>
<script>{}</script>"#,
        esc(generated),
        include_str!("../../../assets/filter.js")
    );
    b
}

fn attempt_body(generated: &str) -> String {
    format!(
        "{}<footer>Updated {}</footer>",
        include_str!("../../../assets/attempt.html"),
        esc(generated)
    )
}

fn render_notes(b: &mut String, record: &LeaderboardRecord) {
    if record.note.is_some() || record.note_long.is_some() {
        let _ = write!(
            b,
            r#"<p class="history"><a href="{REPO_URL}/blob/main/leaderboard/leaderboard.json">Read the original notes in the board records</a></p>"#
        );
    }
}

fn render_attempts(b: &mut String, attempts: &[&AttemptRecord]) {
    if attempts.is_empty() {
        return;
    }
    let _ = writeln!(b, "<div class=\"scroll\">");
    let _ = writeln!(
        b,
        "<table>\n<tr><th>date</th><th>solver</th><th>outcome</th>\
         <th>result today</th><th>record</th></tr>"
    );
    for a in attempts {
        // The observed score — what this repository's verifier just measured
        // under the current contract (the exhaustive aggregate or worst
        // required epoch) — never the record's claimed numbers. A candidate
        // that exists but cannot be verified says so explicitly; "—" means no
        // candidate was claimed.
        let best = if let Some(reason) = a.replay.as_ref().and_then(|r| r.rejected.as_ref()) {
            esc(reason)
        } else {
            match (&a.observed, &a.observed_error) {
                (Some(o), _) => format!("{}/{}", o.correct_cases, o.total_cases),
                (None, Some(_)) => "unverifiable".to_string(),
                (None, None) => "—".to_string(),
            }
        };
        let mut links = format!("<a href=\"{REPO_URL}/blob/main/{}\">json</a>", esc(&a.path));
        if let Some(report) = &a.report {
            let _ = write!(
                links,
                " · <a href=\"{REPO_URL}/blob/main/{}\">report</a>",
                esc(report)
            );
        }
        if let Some(program) = &a.best_candidate {
            let _ = write!(
                links,
                r#" · <a href="{REPO_URL}/blob/main/{}">program</a>"#,
                esc(&program.program)
            );
        }
        // Lineage: the prior attempts this one built on, so the corpus's
        // compounding is visible on the page, not just implied.
        if !a.builds_on.is_empty() {
            // Link only citations that resolve. A record may cite one that was
            // rejected on its own merits or has not landed yet, and a dead link
            // helps nobody.
            let cited: Vec<String> = a
                .builds_on
                .iter()
                .filter(|prior| std::path::Path::new(REPO_ROOT).join(prior).exists())
                .map(|prior| {
                    let label = std::path::Path::new(prior)
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| prior.clone());
                    format!(
                        "<a href=\"{REPO_URL}/blob/main/{}\">{}</a>",
                        esc(prior),
                        esc(&label)
                    )
                })
                .collect();
            if !cited.is_empty() {
                let _ = write!(links, " · builds on {}", cited.join(", "));
            }
        }
        let mut detail = String::new();
        if let Some(r) = a.replay.as_ref().filter(|r| r.rejected.is_none()) {
            let _ = write!(
                detail,
                r#"<small>{} bytes · stopped on {} of {}</small>"#,
                r.source_bytes, r.halted, r.cases
            );
            for (i, count) in r
                .correct_prefix
                .iter()
                .enumerate()
                .take(r.correct_prefix.len().saturating_sub(1))
            {
                let _ = write!(
                    detail,
                    "<small>First {} correct on {count} inputs</small>",
                    plural((i + 1) as u64, "byte")
                );
            }
        }
        let _ = writeln!(
            b,
            "<tr><td class=\"dim\">{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&a.date),
            esc(a.solver.as_ref().map(|s| s.display.as_str()).unwrap_or("—")),
            esc(&a.outcome),
            format!("{best}{detail}"),
            links,
        );
    }
    let _ = writeln!(b, "</table></div>");
}

/// Aggregate attempt headline: shown on every open rung (a `0 recorded`
/// invitation included), and on solved rungs once attempts exist.
fn render_attempt_summary(b: &mut String, open: bool, agg: Option<&crate::stats::RungAggregate>) {
    let attempts = agg.map(|a| a.attempts).unwrap_or(0);
    if attempts == 0 && !open {
        return;
    }
    let _ = writeln!(b, "<h2 id=\"attempts\">Attempts</h2>");
    if attempts == 0 {
        b.push_str("<p>Nobody has submitted an attempt for this problem yet. <a href=\"../attempt.html\">How to share your work</a></p>");
        return;
    }
    let _ = write!(b, "<p>{}", plural(attempts, "recorded attempt"));
    if let Some(a) = agg {
        if let Some(best) = a.best_fragment() {
            let _ = write!(b, " · Best score {best}");
        }
        if let Some(last) = &a.latest {
            let _ = write!(b, " · Latest {}</p>", esc(last));
        } else {
            b.push_str("</p>");
        }
    }
}

fn detail_body(
    record: &LeaderboardRecord,
    rung: &Rung,
    entry: Option<&SolvedEntry>,
    attempts: &[&AttemptRecord],
    origin: Option<&AttemptRecord>,
    aggregate: Option<&crate::stats::RungAggregate>,
    generated: &str,
) -> String {
    let mut b = String::new();
    let ladder = crate::ladder::load_ladder();
    let p = ladder
        .rungs
        .iter()
        .find(|p| p.rung_id == record.rung_id)
        .expect("problem description");
    let number = record.rank.unwrap_or_default();
    let rule = crate::ladder::evidence(rung);
    let _ = write!(
        b,
        r#"<main class="detail">
<p class="problem-no">Problem #{number} · {}</p><h1>{}</h1>
<p class="doc-intro">{}</p>
<p class="limits">Up to {} bytes of code · {} steps per input</p>
{}
<h2 id="evidence">How we check the answer</h2>
<p class="long">{}</p>"#,
        status_cell(record),
        esc(&p.title),
        esc(&p.summary),
        rung.max_program_len,
        rung.max_steps_per_case,
        open::examples(rung),
        esc(&rule.detail)
    );
    if matches!(rung.family, crate::Family::Stream) {
        b.push_str("<p class=\"long\">A read after the last byte gives the number 59,048. That tells you the input has ended.</p>");
    }
    if rung.id == "L1.R0.echo-1" {
        b.push_str("<p class=\"long\">The input here begins with <code>cb</code>. What happens if the first byte is <code>41</code> instead? Try this after you <a href=\"../attempt.html\">build the software</a>.</p><pre>./target/release/malbolge-rungs execute --program solutions/echo/echo-first-byte.mal --input-hex 41</pre>");
    }
    let _=write!(b,"<details class=\"rules\"><summary>Problem ID and test settings</summary><p><code>{}</code> · <a href=\"../api/registry.json\">All limits</a> · <a href=\"../methodology.html\">Scoring</a></p><p>{}</p></details>",esc(&rung.id),esc(&p.rationale));
    let related = open::related(&rung.id);
    if !related.is_empty() {
        let _=write!(b,"<h2>Where to start</h2><p class=\"long\">{related}</p><p><a href=\"../experiments.html\">Try extra inputs and compare earlier programs</a></p>");
    }
    if entry.is_none() {
        let _ = write!(
            b,
            r#"<h2>Try your program</h2>
<p class="long">You’ll need Git and Rust. The first three commands download and build the software. Save your program as <code>candidate.mal</code> in the <code>malbolge-rungs</code> directory, then run the last command. It checks the answers on your computer.</p>
<pre>git clone {REPO_URL}
cd malbolge-rungs
cargo build --release --locked
./target/release/malbolge-rungs verify --rung {} --program candidate.mal --json</pre>
<p><a href="../attempt.html">First time here? Run a working example.</a></p>"#,
            esc(&rung.id)
        );
    }

    if let Some(solver) = &record.solver {
        if let Some(url) = solver.harness_url.as_deref().and_then(safe_url) {
            let _ = writeln!(b, "<p><a href=\"{url}\">About the software used</a></p>");
        }
    }
    if let Some(entry) = entry {
        let source = String::from_utf8_lossy(&entry.program);
        // Preserve both file digests for readers comparing older records.
        // The size limit applies to the original file, including whitespace.
        let canonical = classic_malbolge::canonicalize_fixture_source(&entry.program)
            .unwrap_or_else(|_| entry.program.clone());
        let canon_sha = hex::encode(Sha256::digest(&canonical));

        let _ = writeln!(b, "<h2>The program</h2>");
        let _ = write!(
            b,
            r#"<p><a href="{REPO_URL}/blob/main/{}">View the file on GitHub</a> · {} bytes on disk</p><pre>{}</pre>"#,
            esc(record.best_program.as_deref().unwrap_or("")),
            entry.program.len(),
            esc(&source)
        );
        if entry.program.ends_with(b"\n") {
            b.push_str("<p>The file ends with a newline. It counts toward the size limit.</p>");
        }
        let _=write!(b,"<details><summary>Check that you have the same file</summary><p>SHA-256 of the file</p><code>{}</code>",hex::encode(Sha256::digest(&entry.program)));
        if canonical != entry.program {
            let _=write!(b,"<p>After cleaning up extra spaces and line endings ({} bytes)</p><code>{canon_sha}</code>",canonical.len());
        }
        b.push_str("</details>");
        if let Some(solver) = &record.solver {
            let _ = writeln!(b, "<h2 id=\"solver\">Who solved it?</h2>\n<dl>");
            let _ = writeln!(b, "<dt>name</dt><dd>{}</dd>", credit(solver));
            if let Some(model) = &solver.model {
                let _ = writeln!(b, "<dt>model</dt><dd>{}</dd>", esc(model));
            }
            if let Some(provider) = &solver.provider {
                let _ = writeln!(b, "<dt>provider</dt><dd>{}</dd>", esc(provider));
            }
            if let Some(date) = &record.date {
                let _ = writeln!(b, "<dt>date</dt><dd>{}</dd>", esc(date));
            }
            let _ = writeln!(b, "</dl>");
            if let Some(harness) = &solver.harness {
                let _ = writeln!(
                    b,
                    "<details><summary>Software used</summary><p>{}</p></details>",
                    esc(harness)
                );
            }
        }

        if let Some(manifest) = &record.manifest {
            let _ = writeln!(
                b,
                "<details><summary>Details supplied by the solver</summary>\n<dl>"
            );
            for (key, value) in manifest {
                let shown = match value {
                    serde_json::Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                let _ = writeln!(b, "<dt>{}</dt><dd>{}</dd>", esc(key), esc(&shown));
            }
            let _ = writeln!(b, "</dl></details>");
        }

        render_notes(&mut b, record);

        let _ = write!(
            b,
            r#"<details class="transcript"><summary>See the test results</summary><p>We ran {} of tests when we built this page. For some problems we try more inputs than the rules require.</p>"#,
            plural(entry.outcome.epochs.len() as u64, "group")
        );
        // Print only what a reader can use. Seed-independent families derive
        // identical cases every epoch, so one table carries all the evidence;
        // exhaustive first-byte sweeps run 256 epochs whose full case tables
        // would be transcript bulk, so they get a per-epoch aggregate instead.
        // The collapse claim ("ran identically") is asserted only after the
        // epochs were CHECKED equal — the family is a reason to expect it,
        // not evidence of it, and a future seed-consulting variant of either
        // family must degrade to the full transcript, not a false sentence.
        let seed_independent = matches!(
            rung.family,
            crate::types::Family::FiniteMap | crate::types::Family::CoverageTransform
        ) && entry
            .outcome
            .epochs
            .windows(2)
            .all(|w| w[0].cases == w[1].cases);
        if rung.sweeps_first_byte() {
            let total: u64 = entry
                .outcome
                .epochs
                .iter()
                .map(|e| u64::from(e.total_cases))
                .sum();
            let correct: u64 = entry
                .outcome
                .epochs
                .iter()
                .map(|e| u64::from(e.correct_cases))
                .sum();
            let _=write!(b,"<p>The program gave the right answer and stopped on {correct} of {total} inputs.</p>");
        } else {
            let shown: Vec<_> = if seed_independent {
                entry.outcome.epochs.iter().take(1).collect()
            } else {
                entry.outcome.epochs.iter().collect()
            };
            if seed_independent && entry.outcome.epochs.len() > 1 {
                b.push_str("<p>Every group gave the same results on the same inputs. The first group is shown below.</p>");
            }
            for ep in shown {
                let _ = write!(
                    b,
                    "<p>Group {} · {} of {} correct</p>",
                    ep.epoch + 1,
                    ep.correct_cases,
                    ep.total_cases
                );
                let _ = writeln!(
                    b,
                    "<table>\n<tr><th class=\"num\">case</th><th>input</th>\
                     <th>expected</th><th>observed</th><th>status</th></tr>"
                );
                for c in &ep.cases {
                    let _ = writeln!(
                        b,
                        "<tr><td class=\"num\">{}</td><td>{}</td><td>{}</td><td>{}</td>\
                         <td class=\"{}\">{}</td></tr>",
                        c.index,
                        esc(&truncate_hex(&c.input_hex)),
                        esc(&c.expected_hex),
                        esc(c.observed_hex.as_deref().unwrap_or("—")),
                        if c.correct { "solved" } else { "unverified" },
                        if c.correct { "ok" } else { "MISS" },
                    );
                }
                let _ = writeln!(b, "</table>");
            }
        }

        let _ = writeln!(
            b,
            "</details><h2>Run it yourself</h2>\n<pre>git clone {REPO_URL}\ncd malbolge-rungs\n\
             cargo run --release --locked -p harness -- verify --rung {} --program {} --epochs {} --verbose</pre>",
            esc(&record.rung_id),
            esc(record.best_program.as_deref().unwrap_or("")),
            entry.outcome.epochs.len()
        );
        // A rung nobody aimed at still has a provenance: the record of the
        // attempt whose program happened to clear it. Without this the page
        // shows a solve, zero attempts, and no way to reach the work behind it.
        if let Some(o) = origin {
            let _ = write!(
                b,
                r#"<p>The same program was submitted for <a href="{}.html">{}</a>. <a href="{REPO_URL}/blob/main/{}">Read that attempt</a>.</p>"#,
                esc(&o.rung_id),
                esc(&o.rung_id),
                esc(&o.path)
            );
        }
        render_attempt_summary(&mut b, false, aggregate);
        render_attempts(&mut b, attempts);
    } else {
        render_attempt_summary(&mut b, true, aggregate);
        render_attempts(&mut b, attempts);
    }
    let _ = writeln!(b, "</main><footer>Updated {}.</footer>", esc(generated));
    b
}

fn truncate_hex(hex: &str) -> String {
    if hex.len() > 16 {
        format!("{}…", &hex[..16])
    } else {
        hex.to_string()
    }
}
