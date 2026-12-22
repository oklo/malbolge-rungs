//! Optional checks for developers. See the experiments page for examples.
use anyhow::{bail, Result};
use clap::{Parser, ValueEnum};
use classic_malbolge::{
    ClassicExecutionLimits, ClassicExecutionStatus, ClassicMalbolgeError, ClassicMalbolgeExecutor,
    NativeClassicBackend,
};
use harness::{
    experiments::{expected, streams},
    Transform,
};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Clone, Copy, ValueEnum)]
enum Test {
    CopyShort,
    ReverseShort,
    SwapPair,
    XorPair,
    XorRoomy,
    Rotate,
    Swap,
    Copy,
    Length,
    Sum,
    Reverse,
    SwapFour,
    XorFour,
}

#[derive(Parser)]
#[command(about = "Try extra inputs. These results are separate from board scores.")]
struct Args {
    test: Test,
    program: PathBuf,
}

#[derive(Default)]
struct Counts {
    total: u32,
    halted: u32,
    exact: u32,
    positions: [u32; 4],
}

fn main() -> Result<()> {
    let args = Args::parse();
    let program = std::fs::read(&args.program)?;
    use Test::*;
    let (rule, width, bytes, steps) = match args.test {
        CopyShort => (Transform::Identity, 2, 8192, 65536),
        ReverseShort => (Transform::Reverse, 2, 8192, 65536),
        XorPair => (Transform::XorMask, 2, 384, 4096),
        SwapPair => (Transform::NibbleMap, 2, 512, 16384),
        XorRoomy => (Transform::XorMask, 2, 4096, 16384),
        Rotate => (Transform::RotateLeft, 1, 4096, 2048),
        Swap => (Transform::NibbleMap, 1, 4096, 2048),
        XorFour => (Transform::XorMask, 4, 4096, 16384),
        SwapFour => (Transform::NibbleMap, 4, 4096, 16384),
        Copy => (Transform::Identity, 255, 4096, 262144),
        Reverse => (Transform::Reverse, 255, 4096, 262144),
        Length => (Transform::Length, 1, 4096, 262144),
        Sum => (Transform::Checksum, 1, 4096, 262144),
    };
    let limits = ClassicExecutionLimits {
        max_program_len: bytes,
        max_steps: steps,
        max_output_len: width,
        max_memory_cells: 59049,
    };
    let mut groups = BTreeMap::<usize, Counts>::new();
    let mut run = |input: &[u8]| -> Result<()> {
        let counts = groups.entry(input.len()).or_default();
        counts.total += 1;
        let got = match NativeClassicBackend.execute(&program, input, &limits) {
            Ok(r) if r.status == ClassicExecutionStatus::Halted => r.output,
            Err(
                e @ (ClassicMalbolgeError::InvalidSource { .. }
                | ClassicMalbolgeError::ProgramTooLarge { .. }),
            ) => return Err(e.into()),
            _ => return Ok(()),
        };
        let want = expected(input, rule);
        counts.halted += 1;
        counts.exact += u32::from(got == want);
        for (counter, (a, b)) in counts.positions.iter_mut().zip(got.iter().zip(&want)) {
            *counter += u32::from(a == b);
        }
        Ok(())
    };
    match args.test {
        CopyShort | ReverseShort | XorPair | SwapPair | XorRoomy => {
            if matches!(args.test, CopyShort | ReverseShort) {
                run(&[])?;
                for v in 0..=255 {
                    run(&[v])?;
                }
            }
            for pair in 0..=u16::MAX {
                run(&pair.to_be_bytes())?;
            }
        }
        Rotate | Swap => {
            for v in 0..=255 {
                run(&[v])?;
            }
        }
        XorFour | SwapFour => {
            // 256 repeated, 256 alternating, 4 x 255 single-position changes.
            for v in 0..=255 {
                run(&[v; 4])?;
                run(&[v, !v, v, !v])?;
                if v != 0 {
                    for pos in 0..4 {
                        let mut data = [0; 4];
                        data[pos] = v;
                        run(&data)?;
                    }
                }
            }
        }
        _ => {
            for row in streams() {
                run(&row)?;
            }
        }
    }
    println!(
        "Practice only · {} source bytes · limit {bytes} bytes · {steps} steps per input",
        program.len()
    );
    let mut correct = 0;
    let mut total = 0;
    for (len, c) in groups {
        println!(
            "Input length {len} · {} of {} correct · {} halted",
            c.exact, c.total, c.halted
        );
        if matches!(len, 2 | 4) && width == len as u64 {
            println!(
                "  Matching bytes by position on clean halts {:?}",
                &c.positions[..len]
            );
        }
        correct += c.exact;
        total += c.total;
    }
    println!("Total {correct}/{total}");
    if correct != total {
        bail!("Some practice cases failed.")
    }
    Ok(())
}
