//! Contact: two tapes touch, are read as one program, and run under the universe's laws.
//! The program can rewrite itself and its partner, which is the only way anything here
//! changes on purpose, and so the only way anything could ever copy itself.

use crate::laws::{Laws, Op};

/// Run `tape` (usually two tapes laid end to end) for at most `limit` steps. Returns the
/// number of steps executed.
pub fn run(laws: &Laws, tape: &mut [u8], limit: u32) -> u32 {
    let n = tape.len();
    if n == 0 {
        return 0;
    }
    let (mut h0, mut h1) = if laws.heads_from_tape && n >= 2 {
        (tape[0] as usize % n, tape[1] as usize % n)
    } else {
        (0, 0)
    };
    let table = &laws.table;
    let null = laws.null;
    let mut ip = 0usize;
    let mut steps = 0u32;
    while ip < n && steps < limit {
        steps += 1;
        match table[tape[ip] as usize] {
            Op::Nop => {}
            Op::H0Dec => h0 = if h0 == 0 { n - 1 } else { h0 - 1 },
            Op::H0Inc => h0 = if h0 + 1 == n { 0 } else { h0 + 1 },
            Op::H1Dec => h1 = if h1 == 0 { n - 1 } else { h1 - 1 },
            Op::H1Inc => h1 = if h1 + 1 == n { 0 } else { h1 + 1 },
            Op::Inc => tape[h0] = tape[h0].wrapping_add(1),
            Op::Dec => tape[h0] = tape[h0].wrapping_sub(1),
            Op::Copy01 => tape[h1] = tape[h0],
            Op::Copy10 => tape[h0] = tape[h1],
            Op::Open => {
                if tape[h0] == null {
                    match matching_close(table, tape, ip) {
                        Some(j) => ip = j,
                        None => break,
                    }
                }
            }
            Op::Close => {
                if tape[h0] != null {
                    match matching_open(table, tape, ip) {
                        Some(j) => ip = j,
                        None => break,
                    }
                }
            }
            Op::Swap => tape.swap(h0, h1),
            Op::Xor => tape[h1] ^= tape[h0],
            Op::Flip => tape[h0] = !tape[h0],
            Op::Meet => h0 = h1,
            Op::Skip => {
                if tape[h0] & 1 == 0 {
                    ip += 1;
                }
            }
            Op::Halt => break,
        }
        ip += 1;
    }
    steps
}

fn matching_close(table: &[Op], tape: &[u8], from: usize) -> Option<usize> {
    let mut depth = 1u32;
    for (j, &b) in tape.iter().enumerate().skip(from + 1) {
        match table[b as usize] {
            Op::Open => depth += 1,
            Op::Close => {
                depth -= 1;
                if depth == 0 {
                    return Some(j);
                }
            }
            _ => {}
        }
    }
    None
}

fn matching_open(table: &[Op], tape: &[u8], from: usize) -> Option<usize> {
    let mut depth = 1u32;
    for j in (0..from).rev() {
        match table[tape[j] as usize] {
            Op::Close => depth += 1,
            Op::Open => {
                depth -= 1;
                if depth == 0 {
                    return Some(j);
                }
            }
            _ => {}
        }
    }
    None
}

/// One deterministic contact between `a` and `b` (a first), as the lab performs it:
/// concatenate, run at the given light, split back. Returns steps executed.
pub fn contact(laws: &Laws, a: &mut [u8], b: &mut [u8], light: u32) -> u32 {
    let mut joint = Vec::with_capacity(a.len() + b.len());
    joint.extend_from_slice(a);
    joint.extend_from_slice(b);
    let steps = run(laws, &mut joint, laws.steps_at(light));
    let (left, right) = joint.split_at(a.len());
    a.copy_from_slice(left);
    b.copy_from_slice(right);
    steps
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// BFF-like laws with fixed byte assignments, for hand-written programs.
    pub(crate) fn bff() -> Laws {
        let mut l = Laws::generate(0);
        l.table = vec![Op::Nop; 256];
        for (b, op) in [
            (b'<', Op::H0Dec), (b'>', Op::H0Inc), (b'{', Op::H1Dec), (b'}', Op::H1Inc),
            (b'+', Op::Inc), (b'-', Op::Dec), (b'.', Op::Copy01), (b',', Op::Copy10),
            (b'[', Op::Open), (b']', Op::Close),
        ] {
            l.table[b as usize] = op;
        }
        l.null = 0;
        l.heads_from_tape = false;
        l.step_limit = 8192;
        l
    }

    #[test]
    fn counted_loop_runs_to_null() {
        let mut l = bff();
        l.heads_from_tape = true;
        // read head on byte 10 (value 5); "[-]" decrements it to null and falls through.
        let mut t = vec![0u8; 16];
        t[0] = 10;
        t[2..5].copy_from_slice(b"[-]");
        t[10] = 5;
        let steps = run(&l, &mut t, 1_000);
        assert_eq!(t[10], 0);
        assert!(steps > 10 && steps < 40, "{steps} steps");
    }

    #[test]
    fn unmatched_bracket_halts() {
        let mut l = bff();
        l.heads_from_tape = true;
        let mut t = b"[\x00\x00".to_vec();
        // read head lands on byte 91 % 3 = 1, which is null -> jump forward; no close -> halt
        assert_eq!(run(&l, &mut t, 100), 1);
    }

    #[test]
    fn hand_written_replicator_copies_itself_into_its_partner() {
        let mut l = bff();
        l.heads_from_tape = true;
        // bytes 0,1 place the heads (read at 2, write at 66); "[.>}]" copies until null.
        let mut tape = vec![0u8; 128];
        tape[0] = 2;
        tape[1] = 66;
        tape[2..7].copy_from_slice(b"[.>}]");
        for t in tape.iter_mut().take(64).skip(7) {
            *t = b'*'; // inert, non-null filler so the copy runs to the end of the half
        }
        run(&l, &mut tape, 100_000);
        assert_eq!(tape[66..128], tape[2..64], "the partner half now carries the program");
    }
}
