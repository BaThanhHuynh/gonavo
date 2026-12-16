const MAX_DP_NEEDLE: usize = 32;
const MAX_DP_HAY: usize = 128;

#[inline]
pub fn is_subsequence(needle: &[u8], hay: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if needle.len() > hay.len() {
        return false;
    }
    let mut at = 0;
    for &byte in needle {
        let Some(offset) = memchr::memchr(byte, &hay[at..]) else {
            return false;
        };
        at += offset + 1;
    }
    true
}

pub fn max_raw_score(needle: &[u8]) -> i32 {
    if needle.is_empty() {
        return 0;
    }
    let mut total = 40i32;
    for &prev in &needle[..needle.len() - 1] {
        total += if is_boundary_byte(prev) { 46 } else { 30 };
    }
    total
}

fn is_boundary_byte(byte: u8) -> bool {
    matches!(byte, b' ' | b'-' | b'_' | b'.' | b'/' | b'\\' | b'(' | b'[')
}

fn is_boundary_char(ch: char) -> bool {
    matches!(ch, ' ' | '-' | '_' | '.' | '/' | '\\' | '(' | '[')
}

fn byte_bonus(hay: &[u8], index: usize) -> i32 {
    if index == 0 {
        24
    } else if is_boundary_byte(hay[index - 1]) {
        18
    } else {
        0
    }
}

fn char_bonus(hay: &[char], index: usize) -> i32 {
    if index == 0 {
        24
    } else if is_boundary_char(hay[index - 1]) {
        18
    } else {
        0
    }
}

pub fn score(needle: &[u8], hay: &[u8]) -> Option<i32> {
    if needle.is_empty() {
        return Some(0);
    }
    if !is_subsequence(needle, hay) {
        return None;
    }
    score_subsequence(needle, hay)
}

pub fn score_subsequence(needle: &[u8], hay: &[u8]) -> Option<i32> {
    if needle.is_empty() {
        return Some(0);
    }
    let raw = if needle.len() <= MAX_DP_NEEDLE && hay.len() <= MAX_DP_HAY {
        score_dp(needle, hay)
    } else {
        score_greedy(needle, hay)
    };
    let min_raw = (needle.len() as i32) * 14;
    if needle.len() >= 3 && raw < min_raw {
        return None;
    }
    Some(raw - (hay.len() as i32) / 4)
}

fn score_dp(needle: &[u8], hay: &[u8]) -> i32 {
    const NEG: i32 = i32::MIN / 4;
    let m = needle.len();
    let n = hay.len();
    let mut first_pos = [0usize; MAX_DP_NEEDLE];
    let mut last_pos = [0usize; MAX_DP_NEEDLE];
    let mut at = 0usize;
    for i in 0..m {
        let Some(off) = memchr::memchr(needle[i], &hay[at..]) else {
            return NEG;
        };
        at += off;
        first_pos[i] = at;
        at += 1;
    }
    let mut end = n;
    for i in (0..m).rev() {
        let Some(pos) = memchr::memrchr(needle[i], &hay[..end]) else {
            return NEG;
        };
        last_pos[i] = pos;
        end = pos;
    }

    let mut prev_buf = [0i32; MAX_DP_HAY];
    let mut curr_buf = [0i32; MAX_DP_HAY];
    let mut prev_match = &mut prev_buf[..n];
    let mut curr_match = &mut curr_buf[..n];

    let first = needle[0];
    let mut prev_lo = first_pos[0];
    let mut prev_hi = last_pos[0];
    for j in prev_lo..=prev_hi {
        prev_match[j] = if hay[j] == first {
            16 + byte_bonus(hay, j) - (j as i32).min(12)
        } else {
            NEG
        };
    }

    for i in 1..m {
        let want = needle[i];
        let lo = first_pos[i];
        let hi = last_pos[i];
        let mut best_gap = NEG;
        for &prev in &prev_match[prev_lo..(lo - 1).min(prev_hi + 1)] {
            best_gap = (prev - 3).max(best_gap - 1);
        }
        let gap_before = lo.saturating_sub(1).saturating_sub(prev_hi + 1);
        if gap_before > 0 {
            best_gap -= gap_before as i32;
        }
        for j in lo..=hi {
            let prev = if j - 1 <= prev_hi {
                prev_match[j - 1]
            } else {
                NEG
            };
            best_gap = (prev - 3).max(best_gap - 1);
            if hay[j] == want {
                let prior = (prev + 12).max(best_gap);
                curr_match[j] = if prior > NEG / 2 {
                    prior + 16 + byte_bonus(hay, j)
                } else {
                    NEG
                };
            } else {
                curr_match[j] = NEG;
            }
        }
        std::mem::swap(&mut prev_match, &mut curr_match);
        prev_lo = lo;
        prev_hi = hi;
    }
    let mut best = NEG;
    for &val in &prev_match[prev_lo..=prev_hi] {
        if val > best {
            best = val;
        }
    }
    best
}

fn score_greedy(needle: &[u8], hay: &[u8]) -> i32 {
    let mut at = 0;
    let mut prev: Option<usize> = None;
    let mut total = 0;
    for &byte in needle {
        let Some(offset) = memchr::memchr(byte, &hay[at..]) else {
            return i32::MIN / 4;
        };
        let pos = at + offset;
        total += 16 + byte_bonus(hay, pos);
        if let Some(p) = prev {
            if pos == p + 1 {
                total += 12;
            } else {
                total -= 3 + (pos - p - 1).min(20) as i32;
            }
        }
        prev = Some(pos);
        at = pos + 1;
    }
    total
}

pub fn score_tokens(tokens: &[&[u8]], hay: &[u8]) -> Option<i32> {
    if tokens.is_empty() {
        return None;
    }
    let mut total = 0i32;
    for &token in tokens {
        total = total.saturating_add(score(token, hay)?);
    }
    Some(total)
}

pub fn match_positions(needle: &[char], hay: &[char]) -> Option<Vec<usize>> {
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    if let Some(start) = hay
        .windows(needle.len())
        .position(|window| window == needle)
    {
        return Some((start..start + needle.len()).collect());
    }
    let mut check = 0;
    for &ch in needle {
        let pos = hay[check..].iter().position(|&c| c == ch)?;
        check += pos + 1;
    }
    let m = needle.len();
    let n = hay.len();
    if m > MAX_DP_NEEDLE || n > MAX_DP_HAY {
        let mut out = Vec::with_capacity(m);
        let mut at = 0;
        for &ch in needle {
            let pos = hay[at..].iter().position(|&c| c == ch)?;
            out.push(at + pos);
            at += pos + 1;
        }
        return Some(out);
    }
    const NEG: i32 = i32::MIN / 4;
    let mut match_score = vec![NEG; m * n];
    let mut back = vec![0usize; m * n];

    for j in 0..n {
        if hay[j] == needle[0] {
            match_score[j] = 16 + char_bonus(hay, j) - (j as i32).min(12);
        }
    }

    for (i, &want) in needle.iter().enumerate().skip(1) {
        let mut best_gap = NEG;
        let mut best_gap_pos = 0usize;
        let prev_row = (i - 1) * n;
        let curr_row = i * n;
        for j in 0..n {
            if j > 0 {
                let prev = match_score[prev_row + j - 1];
                let start_gap = if prev > NEG / 2 { prev - 3 } else { NEG };
                let extend_gap = if best_gap > NEG / 2 {
                    best_gap - 1
                } else {
                    NEG
                };
                if start_gap >= extend_gap {
                    best_gap = start_gap;
                    best_gap_pos = j - 1;
                } else {
                    best_gap = extend_gap;
                }
            }
            if j >= i && hay[j] == want {
                let prev = match_score[prev_row + j - 1];
                let consec = if prev > NEG / 2 { prev + 12 } else { NEG };
                if consec >= best_gap && consec > NEG / 2 {
                    match_score[curr_row + j] = consec + 16 + char_bonus(hay, j);
                    back[curr_row + j] = j - 1;
                } else if best_gap > NEG / 2 {
                    match_score[curr_row + j] = best_gap + 16 + char_bonus(hay, j);
                    back[curr_row + j] = best_gap_pos;
                }
            }
        }
    }

    let (mut best_j, mut best_val) = (0, NEG);
    let last_row = (m - 1) * n;
    for j in 0..n {
        if match_score[last_row + j] > best_val {
            best_val = match_score[last_row + j];
            best_j = j;
        }
    }
    if best_val <= NEG / 2 {
        return None;
    }
    let mut positions = vec![0usize; m];
    let mut cur = best_j;
    for i in (0..m).rev() {
        positions[i] = cur;
        if i > 0 {
            cur = back[i * n + cur];
        }
    }
    Some(positions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_word_boundaries_and_consecutive_matches() {
        let exact = score(b"mtexe", b"my-tool.exe").unwrap();
        let noisy = score(b"mtexe", b"x_m_something_t_else_x_end.txt").unwrap();
        assert!(exact > noisy);

        let vsc = score(b"vsc", b"visual studio code").unwrap();
        let scattered = score(b"vsc", b"archive_system_cache").unwrap();
        assert!(vsc > scattered);
    }

    #[test]
    fn rejects_missing_or_out_of_order_characters() {
        assert!(score(b"xyz", b"xzy").is_none());
        assert!(!is_subsequence(b"abcd", b"abc"));
    }

    #[test]
    fn highlights_optimal_boundary_positions() {
        let needle: Vec<char> = "vsc".chars().collect();
        let hay: Vec<char> = "visual studio code".chars().collect();
        assert_eq!(match_positions(&needle, &hay), Some(vec![0, 7, 14]));

        let contiguous_needle: Vec<char> = "code".chars().collect();
        assert_eq!(
            match_positions(&contiguous_needle, &hay),
            Some(vec![14, 15, 16, 17])
        );
    }

    #[test]
    fn tight_window_dp_matches_full_matrix_dp() {
        fn reference_dp(needle: &[u8], hay: &[u8]) -> i32 {
            const NEG: i32 = i32::MIN / 4;
            let n = hay.len();
            let mut prev_match = vec![NEG; n];
            let mut curr_match = vec![NEG; n];
            for j in 0..n {
                if hay[j] == needle[0] {
                    prev_match[j] = 16 + byte_bonus(hay, j) - (j as i32).min(12);
                }
            }
            for (i, &want) in needle.iter().enumerate().skip(1) {
                let mut best_gap = NEG;
                curr_match[0] = NEG;
                for j in 1..n {
                    let prev = prev_match[j - 1];
                    let start_gap = if prev > NEG / 2 { prev - 3 } else { NEG };
                    let extend_gap = if best_gap > NEG / 2 {
                        best_gap - 1
                    } else {
                        NEG
                    };
                    best_gap = start_gap.max(extend_gap);
                    if j >= i && hay[j] == want {
                        let consec = if prev > NEG / 2 { prev + 12 } else { NEG };
                        let prior = consec.max(best_gap);
                        curr_match[j] = if prior > NEG / 2 {
                            prior + 16 + byte_bonus(hay, j)
                        } else {
                            NEG
                        };
                    } else {
                        curr_match[j] = NEG;
                    }
                }
                std::mem::swap(&mut prev_match, &mut curr_match);
            }
            prev_match.into_iter().max().unwrap_or(NEG)
        }

        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let alphabet = b"abcde_-. /012";
        for _ in 0..2_000 {
            let hlen = (next() as usize % 64) + 2;
            let hay: Vec<u8> = (0..hlen)
                .map(|_| alphabet[next() as usize % alphabet.len()])
                .collect();
            let nlen = ((next() as usize % 10) + 1).min(hlen);
            let mut idxs: Vec<usize> = (0..nlen).map(|_| next() as usize % hlen).collect();
            idxs.sort_unstable();
            idxs.dedup();
            if idxs.is_empty() {
                continue;
            }
            let needle: Vec<u8> = idxs.iter().map(|&idx| hay[idx]).collect();
            let got = score_dp(&needle, &hay);
            assert_eq!(
                got,
                reference_dp(&needle, &hay),
                "mismatch for needle={needle:?} hay={hay:?}"
            );
            assert!(
                got <= max_raw_score(&needle),
                "bound exceeded for needle={needle:?} hay={hay:?}: {got} > {}",
                max_raw_score(&needle)
            );
            if let Some(final_score) = score_subsequence(&needle, &hay) {
                assert!(
                    final_score <= max_raw_score(&needle) - (hay.len() as i32) / 4,
                    "final bound exceeded"
                );
            }
        }
        let long_hay = b"_a_b_c_d_e_f_g_h_".repeat(12);
        let long_needle = b"abcdefgh";
        assert!(score_greedy(long_needle, &long_hay) <= max_raw_score(long_needle));
    }
}
