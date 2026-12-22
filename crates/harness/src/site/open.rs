use super::{esc, LeaderboardRecord, Status, REPO_URL};
use crate::{
    ladder,
    stats::RungAggregate,
    types::{Family, Rung, Transform},
};
use std::fmt::Write as _;

pub(super) fn best(agg: Option<&RungAggregate>) -> String {
    match agg {
        Some(a) if a.best_correct.is_some() => a.best_fragment().unwrap(),
        Some(a) if a.over_limit > 0 && a.over_limit == a.attempts => "Over size limit".into(),
        Some(a) if a.rejected > 0 && a.rejected == a.attempts => "Couldn’t run".into(),
        Some(_) => "No score".into(),
        None => "No entry".into(),
    }
}

pub(super) fn examples(rung: &Rung) -> String {
    let shown = ladder::examples(rung);
    let (title, header) = match rung.family {
        Family::HashPrefix => ("All inputs and answers", "Input"),
        Family::FiniteMap => ("All inputs and answers", "Input"),
        Family::EchoPrefix => ("Required examples", "Start of input"),
        Family::Stream | Family::CoverageTransform => ("Examples", "Input"),
        _ => ("Examples", "Start of input"),
    };
    let mut s = String::new();
    if rung.transform == Transform::XorMask {
        s.push_str("<p class=\"long\">Write 81 in binary and you get <code>01010001</code>. XOR with 81 flips the three bits where you see a 1 and leaves the others alone. In hexadecimal, 81 is <code>51</code>.</p>");
    }
    if rung.transform == Transform::CrazyMask {
        let _=write!(s,"<p class=\"long\">The operation combines two numbers one base-three digit at a time. See the <a href=\"{REPO_URL}/blob/main/docs/classic-malbolge-51-v0.md\">table of results</a>.</p>");
    }
    let _=write!(s,"<table class=\"examples\"><caption>{title} in hexadecimal</caption><thead><tr><th>{header}</th><th>Print</th></tr></thead><tbody>");
    for e in shown {
        let _ = write!(
            s,
            "<tr><td>{}</td><td>{}</td></tr>",
            e.input_hex,
            if e.output_hex.is_empty() {
                "Nothing"
            } else {
                &e.output_hex
            }
        );
    }
    s.push_str("</tbody></table>");
    s
}

pub(super) fn related(id: &str) -> &'static str {
    match id {
        "L2.X512.xor-1-len512" => {
            r#"Two programs written for <a href="L2.R0.xor-1.html">#36</a> each got 68 of these 256 answers right. The <a href="L2.X1024.xor-1-len1024.html">program for #33</a> got all 256 on its own tests. Can you fit it in 512 bytes?"#
        }
        "L2.R2.rotate-1" => {
            r#"<a href="https://github.com/oklo/malbolge-rungs/blob/main/docs/attempts/2026-11-27-glm-rotate-1.json">GLM’s 68 correct answers</a>"#
        }
        "L2.R0.xor-1" => r#"<a href="L2.X512.xor-1-len512.html">Try twice the space</a>"#,
        "L3.R2.mixed-transform-small" => {
            r#"<a href="L3.R0.reverse-2-multicase.html">How to save a byte while reading the next</a>"#
        }
        "L2.R3.xor-2-multicase" => r#"<a href="L2.X1024.xor-1-len1024.html">XOR for one byte</a>"#,
        "L5.R0.future-transform" => {
            r#"<a href="L3.R2.mixed-transform-small.html">The two-byte version</a>"#
        }
        "L3.R1.xor-4-length-cap" => {
            r#"<a href="L2.R3.xor-2-multicase.html">The two-byte version</a>"#
        }
        "L6.S3.reverse" => {
            r#"<a href="L3.R0.reverse-2-multicase.html">How to reverse two bytes</a>"#
        }
        "L6.S0.cat" | "L6.S1.length" | "L6.S2.checksum" => {
            r#"<a href="https://github.com/oklo/malbolge-rungs/blob/main/docs/attempts/2026-08-11-claude-push-cat.md">An earlier program that detects the end of input</a>"#
        }
        _ => "",
    }
}

pub(super) fn open_body(
    records: &[LeaderboardRecord],
    scores: &std::collections::BTreeMap<String, RungAggregate>,
) -> String {
    let ladder = ladder::load_ladder();
    let open: Vec<_> = records
        .iter()
        .filter(|r| r.status == Status::Open)
        .collect();
    let mut b = String::from(
        r#"<main class="problems"><h1 class="board-title">Open problems</h1>
<p class="board-intro">Choose any problem. Open a row to see what the program should do, how much room you have and what others have tried.</p>
<div class="board-controls" hidden><button type="button" data-filter="" aria-pressed="true">All</button>"#,
    );
    for band in &ladder.bands {
        if !open.iter().any(|r| {
            ladder
                .rungs
                .iter()
                .any(|p| p.rung_id == r.rung_id && p.band == band.id)
        }) {
            continue;
        }
        let _ = write!(
            b,
            r#"<button type="button" data-filter="{}" aria-pressed="false">{}</button>"#,
            esc(&band.id),
            esc(&band.title)
        );
    }
    b.push_str(r##"<input type="search" id="rung-search" aria-label="Search open problems" placeholder="Name or #34"><span id="filter-count" aria-live="polite"></span></div>
<p id="no-results" hidden>No matches. Select All to clear the filters.</p>"##);
    for band in &ladder.bands {
        let mut rows = String::new();
        for rec in &open {
            let Some(p) = ladder
                .rungs
                .iter()
                .find(|p| p.rung_id == rec.rung_id && p.band == band.id)
            else {
                continue;
            };
            let r = crate::find_rung(&p.rung_id).expect("registered problem");
            let id = esc(&p.rung_id);
            let n = rec.rank.unwrap_or_default();
            let title = esc(p.title.split(" · ").next().unwrap_or(&p.title));
            let best = best(scores.get(&r.id));
            let summary = esc(&p.summary);
            let examples = examples(&r);
            let tests = esc(&ladder::evidence(&r).detail);
            let prior = related(&r.id).replace("href=\"L", "href=\"s/L");
            let _ = write!(
                rows,
                r#"<details data-rank="{n}" data-id="{id}">
<summary><span class="number">#{n}</span><span class="problem-name">{title}</span><span class="limit">{} bytes</span><span class="score">{best}</span></summary>
<div class="problem-notes"><p>{summary}</p>{examples}
<p>{tests} Allow up to {} steps per input.</p>
<p>{prior}</p><p><a href="s/{id}.html">See problem #{n} and its attempts →</a></p>
<pre>./target/release/malbolge-rungs verify --rung {id} --program candidate.mal</pre></div></details>"#,
                r.max_program_len, r.max_steps_per_case
            );
        }
        if rows.is_empty() {
            continue;
        }
        let _ = write!(
            b,
            r#"<section class="difficulty-group" id="{}"><div class="problem-heading"><h2>{}</h2><span>Size limit</span><span>Best result</span></div>{rows}</section>"#,
            esc(&band.id),
            esc(&band.title)
        );
    }
    let _ = write!(
        b,
        r#"<p class="reading-guide">Each score counts correct answers. For strings of varying length, the board shows the lowest score in any group of three tests. “No entry” means nobody has submitted work for that problem.</p>
<p><a href="attempt.html">How to run a program</a> · <a href="experiments.html">Try the extra tests</a></p>
</main><script>{}</script>"#,
        include_str!("../../../../assets/filter.js")
    );
    b
}

/// Compare the best measured score at each submitted size. Only include the
/// full one-byte problem, whose score is out of 256 at every size limit.
pub(super) fn xor_progress(records: &[crate::attempts::AttemptRecord]) -> String {
    let mut best = std::collections::BTreeMap::new();
    for a in records {
        let (Some(r), Some(score), Some(program), Some(check)) = (
            crate::find_rung(&a.rung_id),
            &a.observed,
            &a.best_candidate,
            &a.replay,
        ) else {
            continue;
        };
        if r.family != Family::Transform
            || r.transform != Transform::XorMask
            || r.output_bytes != 1
            || score.total_cases != 256
            || check.rejected.is_some()
        {
            continue;
        }
        let name = a
            .solver
            .as_ref()
            .map(|s| s.display.as_str())
            .unwrap_or("Program");
        let row = (score.correct_cases, name, &program.program, &a.rung_id);
        let highest = best.entry(check.source_bytes).or_insert(row);
        if row.0 > highest.0 {
            *highest = row;
        }
    }
    let mut html = String::from("<table class=\"progress\"><thead><tr><th>Bytes</th><th>Correct</th><th>Program</th></tr></thead><tbody>");
    for (size, (score, name, file, problem)) in best {
        let _ = write!(
            html,
            r#"<tr><td>{size}</td><td><a href="s/{}.html#attempts">{score}/256</a><meter aria-label="Correct answers" min="0" max="256" value="{score}"></meter></td><td><a href="{REPO_URL}/blob/main/{}">{}</a></td></tr>"#,
            esc(problem),
            esc(file),
            esc(name)
        );
    }
    html.push_str("</tbody></table>");
    html
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn over_limit_is_not_a_zero() {
        let mut rows: Vec<_> = crate::attempts::load_attempts()
            .into_iter()
            .filter(|a| a.path == "docs/attempts/2026-08-11-claude-push-cat.json")
            .collect();
        assert_eq!(rows.len(), 1);
        crate::attempts::attach_observed(&mut rows);
        let scores = crate::stats::compute_aggregates(&rows);
        let agg = &scores["L6.S0.cat"];
        assert_eq!(agg.over_limit, 1);
        assert_eq!(agg.best_correct, None);
        assert_eq!(best(Some(agg)), "Over size limit");
        assert_eq!(best(None), "No entry");
        let zero = RungAggregate {
            attempts: 1,
            best_correct: Some(0),
            best_total: Some(3),
            ..Default::default()
        };
        assert_eq!(best(Some(&zero)), "0/3");
    }
}
