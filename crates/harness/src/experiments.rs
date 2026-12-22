//! Small experiments that run outside the official board.
use crate::types::Transform;
use serde::Serialize;

pub fn streams() -> Vec<Vec<u8>> {
    let mut rows = vec![vec![]];
    for line in include_str!("../../../assets/stream-examples.txt").lines() {
        let mut sample = hex::decode(line).expect("hex input");
        assert_eq!(sample.len(), 255);
        for n in [1, 2, 3, 8, 32, 64, 127, 128, 255] {
            rows.push(sample[..n].to_vec());
        }
        sample[254] ^= 1;
        rows.push(sample);
    }
    rows
}

pub fn expected(input: &[u8], rule: Transform) -> Vec<u8> {
    match rule {
        Transform::Length => vec![input.len() as u8],
        Transform::Checksum => vec![input.iter().copied().fold(0u8, u8::wrapping_add)],
        _ => crate::challenge::transform_bytes(input, rule),
    }
}

#[derive(Serialize)]
pub struct StreamExample {
    input_hex: String,
    copy_hex: String,
    length_hex: String,
    sum_hex: String,
    reverse_hex: String,
}

pub fn stream_examples() -> Vec<StreamExample> {
    streams()
        .into_iter()
        .map(|v| StreamExample {
            input_hex: hex::encode(&v),
            copy_hex: hex::encode(&v),
            length_hex: hex::encode(expected(&v, Transform::Length)),
            sum_hex: hex::encode(expected(&v, Transform::Checksum)),
            reverse_hex: hex::encode(expected(&v, Transform::Reverse)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_prefixes_and_distinct_endings() {
        let rows = streams();
        assert_eq!(rows.len(), 81);
        assert!(rows[0].is_empty());
        assert_eq!(
            rows.iter().collect::<std::collections::BTreeSet<_>>().len(),
            81
        );
        for group in rows[1..].chunks_exact(10) {
            assert!(group[..8].iter().all(|x| group[8].starts_with(x)));
            assert_eq!(&group[8][..254], &group[9][..254]);
            assert_ne!(group[8][254], group[9][254]);
        }
        assert_eq!(expected(&[255, 2], Transform::Checksum), vec![1]);
        assert_eq!(expected(&[], Transform::Length), vec![0]);
        assert_eq!(expected(&[65, 0, 66], Transform::Reverse), vec![66, 0, 65]);
    }
}
