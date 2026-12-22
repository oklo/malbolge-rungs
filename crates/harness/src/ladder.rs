//! Curated presentation, separate from the versioned evaluator contracts.
use crate::types::{Family, Rung};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct Ladder {
    pub schema: String,
    pub revision: String,
    pub ordering: String,
    pub bands: Vec<Band>,
    pub rungs: Vec<Placement>,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Band {
    pub id: String,
    pub number: String,
    pub title: String,
    pub description: String,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Placement {
    pub rung_id: String,
    pub band: String,
    pub title: String,
    pub summary: String,
    pub calibration: String,
    pub rationale: String,
}
pub fn load_ladder() -> Ladder {
    serde_json::from_str(include_str!("../../../leaderboard/ladder.json"))
        .expect("ladder.json is valid")
}

/// Describe exactly which input evidence a pass supplies. Even a first-byte
/// sweep supplies a public suffix, so it is not exhaustive over VM input strings.
#[derive(Debug, Serialize)]
pub struct Evidence {
    pub label: String,
    pub detail: String,
    pub score_unit: &'static str,
}
pub fn evidence(r: &Rung) -> Evidence {
    let total = r.cases * r.required_epochs();
    let (label, detail, score_unit) = match r.family {
        Family::FiniteMap => (format!("{} listed inputs", r.cases),
            "The program runs once for each byte in the list. Every answer must be correct.".into(), "listed inputs"),
        Family::CoverageTransform => ("All 256 bytes".into(),
            format!("The checker tries every byte from 0 to 255. The program must give the right answer and stop on at least {} of them.", r.required_correct()), "inputs"),
        Family::HashPrefix => (format!("{total} input and answer pairs"),
            format!("The table gives all {total} answers. The checker runs {} groups of {} and reports the lowest group score. Every answer must be correct to pass.", r.required_epochs(),r.cases), "correct in the weakest group"),
        Family::Stream => (format!("{total} strings"),
            format!("The checker gives the program {total} strings in {} groups of {}. Each string can contain {} to {} bytes. The score shows the lowest number correct in any group. A solution must pass all {total} tests.", r.required_epochs(), r.cases,r.min_input_len.unwrap_or(1), r.max_input_len.unwrap_or(1)), "correct in the weakest group"),
        _ if r.sweeps_first_byte() => {
            let times=match r.cases {1=>"once".to_owned(),2=>"twice".to_owned(),n=>format!("{n} times")};
            let tail=if r.output_bytes>1 {"The checker samples the later bytes, so some combinations go untested."} else {"Only the first byte determines the answer."};
            (format!("{total} tests"),format!("Each of the 256 possible first bytes occurs {times}. Each input is 32 bytes long. {tail} All {total} answers must be correct."),"tests")
        },
        _ => {
            let count=if total==1 {"1 required test".to_string()} else {format!("{total} required tests")};
            let detail=if total==1 {"One correct answer and a clean stop are enough to pass. The checker tries just the input in the example."}else{"The checker runs each of the listed inputs separately. The program must give the right answer and stop each time."};
            (count,detail.into(),"tests")
        }
    };
    Evidence {
        label,
        detail,
        score_unit,
    }
}

/// Small examples for the task pages, the command line and the JSON index.
/// Input prefixes are sufficient for the display except for table lookups.
#[derive(Debug, Serialize)]
pub struct Example {
    pub input_hex: String,
    pub output_hex: String,
}

pub fn examples(r: &Rung) -> Vec<Example> {
    use crate::challenge::{derive_cases, derive_seed};
    use crate::types::Transform;
    let ex = |input: &[u8], output: &[u8]| Example {
        input_hex: hex::encode(input),
        output_hex: hex::encode(output),
    };
    match r.family {
        Family::Stream => {
            let samples: &[(&[u8], &[u8])] = match r.transform {
                Transform::Identity => &[(&[65, 0, 66], &[65, 0, 66]), (&[255], &[255])],
                Transform::Length => &[(&[65, 0, 66], &[3]), (&[255], &[1])],
                Transform::Checksum => &[(&[255, 2], &[1]), (&[1, 2], &[3])],
                Transform::Reverse => &[(&[65, 0, 66], &[66, 0, 65]), (&[1, 2], &[2, 1])],
                _ => &[],
            };
            samples.iter().map(|(a, b)| ex(a, b)).collect()
        }
        Family::Transform if r.transform != Transform::CrazyMask => {
            let n = r.output_bytes as usize;
            [[0, 1, 81, 255], [255, 128, 18, 171]]
                .iter()
                .map(|s| {
                    let input = &s[..n];
                    let answer = crate::challenge::transform_bytes(input, r.transform);
                    ex(input, &answer)
                })
                .collect()
        }
        _ => {
            let epochs = if r.family == Family::HashPrefix {
                r.required_epochs()
            } else {
                1
            };
            (0..epochs)
                .flat_map(|epoch| derive_cases(r, &derive_seed(&r.id, epoch), epoch))
                .take(if r.is_coverage() { 2 } else { usize::MAX })
                .map(|c| {
                    let bytes = match r.family {
                        Family::EchoPrefix | Family::Transform => r.output_bytes.max(1) as usize,
                        _ => c.input.len(),
                    };
                    ex(&c.input[..bytes.min(c.input.len())], &c.expected_output)
                })
                .collect()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presentation_covers_each_contract_once_in_contiguous_bands() {
        let ladder = load_ladder();
        let board = crate::leaderboard::load_leaderboard();
        let reg = crate::registry::load_registry();
        let ids: std::collections::BTreeSet<_> =
            ladder.rungs.iter().map(|p| p.rung_id.as_str()).collect();
        assert_eq!(ids.len(), ladder.rungs.len());
        assert_eq!(ids, reg.iter().map(|r| r.id.as_str()).collect());
        assert_eq!(board.len(), reg.len());
        let mut previous_band = 0;
        for (i, rec) in board.iter().enumerate() {
            assert_eq!(rec.rank, Some(i as u32 + 1));
            let p = ladder
                .rungs
                .iter()
                .find(|p| p.rung_id == rec.rung_id)
                .unwrap();
            let band = ladder.bands.iter().position(|b| b.id == p.band).unwrap();
            assert!(band >= previous_band, "band order must remain contiguous");
            previous_band = band;
        }
    }
    #[test]
    fn examples_and_explanations_match_the_tests() {
        let r = crate::registry::find_rung("L3.R0.reverse-2-multicase").unwrap();
        assert!(evidence(&r)
            .detail
            .contains("some combinations go untested"));
        let r = crate::registry::find_rung("L5.R1.future-hash-prefix").unwrap();
        assert_eq!(evidence(&r).label, "20 input and answer pairs");
        assert_eq!(examples(&r).len(), 20);
        let one = crate::registry::find_rung("L1.R0.echo-1").unwrap();
        assert_eq!(examples(&one)[0].input_hex, "cb");
        let xor = crate::registry::find_rung("L2.X512.xor-1-len512").unwrap();
        assert_eq!(examples(&xor)[0].output_hex, "51");
        assert_eq!(examples(&xor)[1].output_hex, "ae");
        let copy = crate::registry::find_rung("L6.S0.cat").unwrap();
        assert_eq!(examples(&copy)[0].output_hex, "410042");
        assert!(evidence(&copy).detail.contains("81 strings"));
    }
    #[test]
    fn xor_milestones_change_only_identity_and_length_budget() {
        let base = crate::registry::find_rung("L2.R0d.xor-1-len4096").unwrap();
        let normalize = |r: Rung| {
            let mut v = serde_json::to_value(r).unwrap();
            for key in ["id", "title", "purpose", "max_program_len"] {
                v.as_object_mut().unwrap().remove(key);
            }
            v
        };
        for cap in [2048, 1024, 512] {
            let r = crate::registry::find_rung(&format!("L2.X{cap}.xor-1-len{cap}")).unwrap();
            assert_eq!(r.max_program_len, cap);
            assert_eq!(normalize(r), normalize(base.clone()));
        }
    }
}
