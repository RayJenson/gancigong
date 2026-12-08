//! Sec-MS-GEC v2 令牌。
//!
//! 微软 2026 年 10 月起强制 v2：令牌形如 `<16位CS64>-<64位SHA256>`，
//! 而且这两套摘要都不是标准实现——SHA-256 换了初始状态、第 14 轮常量和消息填充，
//! CS64 则是微软自造的校验和。所以这里不能换成 `sha2` 之类的标准库，
//! 只能按 edge-tts 的 drm.py 逐行移植。
//!
//! 唯一可信的判据是官方向量回归（见文件末尾测试），位运算改错一位就会全错。

/// 公开的 Edge 朗读客户端令牌
const TRUSTED_CLIENT_TOKEN: &str = "6A5AA1D4EAFF4E9FB37E23D68491D6F4";
/// Windows 文件时间纪元偏移（秒）
const WIN_EPOCH: f64 = 11_644_473_600.0;
const MASK: u64 = 0xFFFF_FFFF;

const SHA256_INITIAL: [u32; 8] = [
    0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A, 0x510E527F, 0x9B05688C, 0x1F83D9AB, 0x5BE0CD19,
];
/// 前 7 字节（固定令牌前缀）之后的中间态
const SHA256_STATE: [u32; 8] = [
    0xFD9FBEA2, 0x91243CE7, 0xBE499094, 0xCD2E1E0A, 0x6C006F49, 0x04BD35AB, 0xFEB0A7E4, 0x03EFFBD2,
];
const SHA256_SCHEDULE: [u32; 14] = [
    0xEB24BF9E, 0x1558691F, 0xA0C09EE2, 0x0CFA32BA, 0xA622EE8C, 0xD1DD9491, 0xC0DD25A0, 0xF9E70AB6,
    0xF0C31573, 0x7058CE4E, 0x7188E606, 0x00E5AB33, 0xD258B060, 0x72766564,
];
const SHA256_ROUND_CONSTANTS: [u32; 64] = [
    0x428A2F98, 0x71374491, 0xB5C0FBCF, 0xE9B5DBA5, 0x3956C25B, 0x59F111F1, 0x923F82A4, 0xAB1C5ED5,
    0xD807AA98, 0x12835B01, 0x243185BE, 0x550C7DC3, 0x72BE5D74, 0x80DEB1FE, 0x9BDC06A7, 0xC19BF174,
    0xE49B69C1, 0xEFBE4786, 0x0FC19DC6, 0x240CA1CC, 0x2DE92C6F, 0x4A7484AA, 0x5CB0A9DC, 0x76F988DA,
    0x983E5152, 0xA831C66D, 0xB00327C8, 0xBF597FC7, 0xC6E00BF3, 0xD5A79147, 0x06CA6351, 0x14292967,
    0x27B70A85, 0x2E1B2138, 0x4D2C6DFC, 0x53380D13, 0x650A7354, 0x766A0ABB, 0x81C2C92E, 0x92722C85,
    0xA2BFE8A1, 0xA81A664B, 0xC24B8B70, 0xC76C51A3, 0xD192E819, 0xD6990624, 0xF40E3585, 0x106AA070,
    0x19A4C116, 0x1E376C08, 0x2748774C, 0x34B0BCB5, 0x391C0CB3, 0x4ED8AA4A, 0x5B9CCA4F, 0x682E6FF3,
    0x748F82EE, 0x78A5636F, 0x84C87814, 0x8CC70208, 0x90BEFFFA, 0xA4506CEB, 0xBEF9A3F7, 0xC67178F2,
];
/// 恢复中断块时替换掉第 14 轮常量
const SHA256_ADJUSTMENT: u32 = 0xC9DC06A7;
const SHA256_SIGMA0_ADJUSTMENT: u32 = 0x059C0B80;
const SHA256_SIGMA1_ADJUSTMENT: u32 = 0x000B92C0;

const CS64_COEFFICIENTS: [(u32, u32); 14] = [
    (0xE82E91B1, 0xB32700D0),
    (0x44DE24C6, 0x88DFF51D),
    (0x3BEB65BC, 0x29514038),
    (0xC89C5933, 0xB328CBDF),
    (0x8D1EC211, 0xD405B4D5),
    (0x314EF5D5, 0x26E55F3C),
    (0xE92491B1, 0x607801C6),
    (0xF0A5B9D5, 0x82B2C1FB),
    (0x06064CF3, 0xFA51A3DA),
    (0xDA79FA60, 0x207CC464),
    (0xBED20560, 0x3C3C74F3),
    (0x89F9C9F8, 0xD2D14B61),
    (0x35FA38C6, 0xBB04A2C1),
    (0xCB49E3C6, 0xC5626167),
];
const CS64_FACTOR: u32 = 0x82893933;
const CS64_ADJUSTMENT0: u32 = 0xF2F90B1A;
const CS64_ADJUSTMENT1: u32 = 0x0B1A0000;

/// 生成 v2 令牌；`unix_ts` 已含时钟偏差校正
pub fn sec_ms_gec(unix_ts: f64) -> String {
    let mut ticks = unix_ts + WIN_EPOCH;
    ticks -= ticks % 300.0;
    ticks *= 1e9 / 100.0;
    let raw = format!("{:.0}{}", ticks, TRUSTED_CLIENT_TOKEN);
    let data = raw.as_bytes();

    let digest = sha256_digest(data);
    let (low, high) = cs64_digest(data, &digest);

    let mut cs = [0u8; 8];
    cs[0..4].copy_from_slice(&low.to_le_bytes());
    cs[4..8].copy_from_slice(&high.to_le_bytes());
    format!("{}-{}", hex_upper(&cs), hex_upper(&digest))
}

fn hex_upper(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{:02X}", b));
    }
    out
}

/// SHA-256 小写 sigma0（旋转在 32 位内截断）
fn sigma0(v: u32) -> u32 {
    (v >> 7) ^ (v << 25) ^ (v >> 18) ^ (v << 14) ^ (v >> 3)
}

fn sigma1(v: u32) -> u32 {
    (v >> 17) ^ (v << 15) ^ (v >> 19) ^ (v << 13) ^ (v >> 10)
}

/// 大 sigma1，按上游写法把三次旋转折进 64 位乘法里，最后一次截断
fn big_sigma1(v: u32) -> u64 {
    let x = (v as u64) * 0x1_0000_0001;
    (x >> 6) ^ (x >> 11) ^ (x >> 25)
}

fn big_sigma0(v: u32) -> u64 {
    let x = (v as u64) * 0x1_0000_0001;
    (x >> 2) ^ (x >> 13) ^ (x >> 22)
}

fn round_constant(index: usize, first_round: usize) -> u32 {
    if first_round == 14 && index == 14 {
        SHA256_ADJUSTMENT
    } else {
        SHA256_ROUND_CONSTANTS[index]
    }
}

fn sha256_rounds(state: [u32; 8], words: &[u32; 64], first_round: usize) -> [u32; 8] {
    let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h) = (
        state[0], state[1], state[2], state[3], state[4], state[5], state[6], state[7],
    );
    let aligned = std::cmp::min(64, ((first_round + 7) / 8) * 8);

    for index in first_round..aligned {
        let t1 = (h as u64)
            + big_sigma1(e)
            + ((g ^ (e & (f ^ g))) as u64)
            + (round_constant(index, first_round) as u64)
            + (words[index] as u64);
        let t2 = big_sigma0(a) + (((a & b) | (c & (a | b))) as u64);
        let na = ((t1 + t2) & MASK) as u32;
        let ne = ((d as u64 + t1) & MASK) as u32;
        h = g;
        g = f;
        f = e;
        e = ne;
        d = c;
        c = b;
        b = a;
        a = na;
    }

    // 八轮一组展开，寄存器名字轮转回原位
    let mut index = aligned;
    while index < 64 {
        let k = &SHA256_ROUND_CONSTANTS;
        let w = words;

        let t1 = (h as u64) + big_sigma1(e) + ((g ^ (e & (f ^ g))) as u64) + (k[index] as u64) + (w[index] as u64);
        d = ((d as u64 + t1) & MASK) as u32;
        h = ((t1 + big_sigma0(a) + (((a & b) | (c & (a | b))) as u64)) & MASK) as u32;

        let t1 = (g as u64) + big_sigma1(d) + ((f ^ (d & (e ^ f))) as u64) + (k[index + 1] as u64) + (w[index + 1] as u64);
        c = ((c as u64 + t1) & MASK) as u32;
        g = ((t1 + big_sigma0(h) + (((h & a) | (b & (h | a))) as u64)) & MASK) as u32;

        let t1 = (f as u64) + big_sigma1(c) + ((e ^ (c & (d ^ e))) as u64) + (k[index + 2] as u64) + (w[index + 2] as u64);
        b = ((b as u64 + t1) & MASK) as u32;
        f = ((t1 + big_sigma0(g) + (((g & h) | (a & (g | h))) as u64)) & MASK) as u32;

        let t1 = (e as u64) + big_sigma1(b) + ((d ^ (b & (c ^ d))) as u64) + (k[index + 3] as u64) + (w[index + 3] as u64);
        a = ((a as u64 + t1) & MASK) as u32;
        e = ((t1 + big_sigma0(f) + (((f & g) | (h & (f | g))) as u64)) & MASK) as u32;

        let t1 = (d as u64) + big_sigma1(a) + ((c ^ (a & (b ^ c))) as u64) + (k[index + 4] as u64) + (w[index + 4] as u64);
        h = ((h as u64 + t1) & MASK) as u32;
        d = ((t1 + big_sigma0(e) + (((e & f) | (g & (e | f))) as u64)) & MASK) as u32;

        let t1 = (c as u64) + big_sigma1(h) + ((b ^ (h & (a ^ b))) as u64) + (k[index + 5] as u64) + (w[index + 5] as u64);
        g = ((g as u64 + t1) & MASK) as u32;
        c = ((t1 + big_sigma0(d) + (((d & e) | (f & (d | e))) as u64)) & MASK) as u32;

        let t1 = (b as u64) + big_sigma1(g) + ((a ^ (g & (h ^ a))) as u64) + (k[index + 6] as u64) + (w[index + 6] as u64);
        f = ((f as u64 + t1) & MASK) as u32;
        b = ((t1 + big_sigma0(c) + (((c & d) | (e & (c | d))) as u64)) & MASK) as u32;

        let t1 = (a as u64) + big_sigma1(f) + ((h ^ (f & (g ^ h))) as u64) + (k[index + 7] as u64) + (w[index + 7] as u64);
        e = ((e as u64 + t1) & MASK) as u32;
        a = ((t1 + big_sigma0(b) + (((b & c) | (d & (b | c))) as u64)) & MASK) as u32;

        index += 8;
    }

    [a, b, c, d, e, f, g, h]
}

fn expand_schedule(words: &mut [u32; 64], first_word: usize) {
    for index in first_word..64 {
        let x = words[index - 2];
        let y = words[index - 15];
        let s1 = (x >> 17) ^ (x << 15) ^ (x >> 19) ^ (x << 13) ^ (x >> 10);
        let s0 = (y >> 7) ^ (y << 25) ^ (y >> 18) ^ (y << 14) ^ (y >> 3);
        words[index] = s1
            .wrapping_add(words[index - 7])
            .wrapping_add(s0)
            .wrapping_add(words[index - 16]);
    }
}

/// 前 7 字节的中间态：上游把固定前缀的哈希预计算成了常量
fn sha256_init(head: &[u8]) -> [u32; 8] {
    let mut words = [0u32; 64];
    words[14] = ((head[0] as u32) << 16) | ((head[1] as u32) << 8) | (head[2] as u32);
    words[15] = u32::from_be_bytes([head[3], head[4], head[5], head[6]]);

    for index in 16..30 {
        let mut value = SHA256_SCHEDULE[index - 16];
        if index - 2 >= 14 {
            value = value.wrapping_add(if index == 16 {
                sigma1(words[index - 2]) ^ SHA256_SIGMA1_ADJUSTMENT
            } else {
                sigma1(words[index - 2])
            });
        }
        if index - 7 >= 14 {
            value = value.wrapping_add(words[index - 7]);
        }
        if index - 15 >= 14 {
            value = value.wrapping_add(if index == 29 {
                sigma0(words[index - 15]) ^ SHA256_SIGMA0_ADJUSTMENT
            } else {
                sigma0(words[index - 15])
            });
        }
        words[index] = value;
    }
    words[30] = sigma1(words[28])
        .wrapping_add(words[23])
        .wrapping_add(sigma0(words[15]))
        .wrapping_add(words[14])
        .wrapping_add(SHA256_ADJUSTMENT)
        .wrapping_sub(SHA256_ROUND_CONSTANTS[14]);

    expand_schedule(&mut words, 31);
    let working = sha256_rounds(SHA256_STATE, &words, 14);
    let mut out = [0u32; 8];
    for i in 0..8 {
        out[i] = SHA256_INITIAL[i].wrapping_add(working[i]);
    }
    out
}

/// 改过的 SHA-256：填充长度带 +57 字节偏移，初始状态从第 7 字节接着算
fn sha256_digest(data: &[u8]) -> [u8; 32] {
    let length = 57 + data.len();
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(&data[7..]);
    padded.push(0x80);
    let zeros = (55i64 - length as i64).rem_euclid(64) as usize;
    padded.extend(std::iter::repeat(0u8).take(zeros));
    padded.extend_from_slice(&((length as u64) * 8).to_be_bytes());

    let mut state = sha256_init(&data[..7]);
    for chunk in padded.chunks_exact(64) {
        let mut words = [0u32; 64];
        for i in 0..16 {
            words[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        expand_schedule(&mut words, 16);
        let working = sha256_rounds(state, &words, 0);
        for i in 0..8 {
            state[i] = state[i].wrapping_add(working[i]);
        }
    }

    let mut out = [0u8; 32];
    for i in 0..8 {
        out[4 * i..4 * i + 4].copy_from_slice(&state[i].to_be_bytes());
    }
    out
}

/// 拆成小端 32 位字，个数补成偶数
fn words_le4_even(data: &[u8]) -> Vec<u32> {
    let mut padded = data.to_vec();
    while padded.len() % 4 != 0 {
        padded.push(0);
    }
    if padded.is_empty() {
        return Vec::new();
    }
    let mut words: Vec<u32> = padded
        .chunks(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    if words.len() % 2 == 1 {
        words.push(0);
    }
    words
}

/// 微软自造的 CS64 校验和，以 SHA-256 摘要为密钥
fn cs64_digest(data: &[u8], digest: &[u8; 32]) -> (u32, u32) {
    let key_a = u32::from_le_bytes([digest[0], digest[1], digest[2], digest[3]]) | 1;
    let key_b = u32::from_le_bytes([digest[4], digest[5], digest[6], digest[7]]) | 1;
    let factors = [
        key_a.wrapping_mul(CS64_FACTOR),
        key_b.wrapping_mul(CS64_FACTOR),
    ];

    let mut terms: Vec<u32> = CS64_COEFFICIENTS
        .iter()
        .enumerate()
        .map(|(i, (coefficient, _))| coefficient.wrapping_mul(factors[i % 2]))
        .collect();
    let mut offsets: Vec<u32> = CS64_COEFFICIENTS.iter().map(|(_, o)| *o).collect();

    let mut buf = Vec::with_capacity(data.len() + 1);
    buf.push(0u8);
    buf.extend_from_slice(data);

    for (index, word) in words_le4_even(&buf).into_iter().enumerate() {
        let mut term = word.wrapping_mul(if index % 2 == 0 { key_a } else { key_b });
        let mut offset = word
            .rotate_left(16)
            .wrapping_mul(if index % 2 == 0 { 0xEF0569FB } else { 0xC31713DB });
        if index == 0 {
            term = term.wrapping_add(CS64_ADJUSTMENT0.wrapping_mul(factors[0]));
            offset = offset.wrapping_add(CS64_ADJUSTMENT1);
        }
        terms.push(term);
        offsets.push(offset);
    }

    let (mut swap_acc, mut swap_last, mut state, mut acc) = (0u32, 0u32, 0u32, 0u32);
    let mut index = 0;
    while index + 1 < terms.len() {
        let (x, y) = (terms[index], terms[index + 1]);

        let t = offsets[index].wrapping_add(x).rotate_left(16);
        let q = t.wrapping_mul(0x76F50F34);
        swap_acc = swap_acc.wrapping_add(q.rotate_left(16).wrapping_mul(0xC3EFEA97).wrapping_add(q));

        let t = offsets[index + 1].wrapping_add(y).rotate_left(16);
        let q = t.wrapping_mul(0x1881CE3C);
        swap_last = q.rotate_left(16).wrapping_mul(0x35BD1EC9).wrapping_add(q);
        swap_acc = swap_acc.wrapping_add(swap_last);

        state = state.wrapping_mul(key_a).wrapping_add(x);
        state = state.rotate_left(16).wrapping_mul(0xCF98B111);
        state = state.rotate_left(16).wrapping_mul(0x87085B9F);
        state = state.rotate_left(16).wrapping_mul(0x12CEB96D);
        state = state.rotate_left(16).wrapping_mul(0x257E1D83);
        acc = acc.wrapping_add(state);

        let mut t = state.wrapping_mul(key_b).wrapping_add(y);
        t = t.rotate_left(16).wrapping_mul(0xA27416F5);
        t = t.rotate_left(16).wrapping_mul(0xD38396FF);
        state = t
            .rotate_left(16)
            .wrapping_mul(0x7C932B89)
            .rotate_left(16)
            .wrapping_mul(0xBFA49F69);
        acc = acc.wrapping_add(state);

        index += 2;
    }

    (swap_last ^ state, swap_acc ^ acc)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 官方向量（与 edge-tts drm.py 逐字节对齐）
    #[test]
    fn matches_official_vectors() {
        assert_eq!(
            sec_ms_gec(1_791_888_000.0),
            "492D7694A183A45E-56E821F95D4579C5B7C7E33DC7303FF379EC36D510213555BBBB9EB17EF15876"
        );
        assert_eq!(
            sec_ms_gec(1_765_000_000.0),
            "B538F7BBB3CD8361-E46801D7149FAB338E06D8EE425515989069F4E177D2D6E7B0E7B586BD9F1D86"
        );
        assert_eq!(
            sec_ms_gec(1_800_000_000.0),
            "99E54519B490BE5C-E162DB0977FBDCB9B86DD8148BF1BCDC3C0303176CE39852A42B415935C20654"
        );
    }

    /// 同一个 5 分钟窗口内的令牌必须一致，否则缓存与重试都会失效
    #[test]
    fn token_is_stable_within_window() {
        assert_eq!(sec_ms_gec(1_765_000_000.0), sec_ms_gec(1_765_000_123.4));
        assert_ne!(sec_ms_gec(1_765_000_000.0), sec_ms_gec(1_765_000_300.0));
    }

    #[test]
    fn token_shape() {
        let token = sec_ms_gec(1_765_000_000.0);
        let (cs, sha) = token.split_once('-').expect("缺少分隔符");
        assert_eq!(cs.len(), 16);
        assert_eq!(sha.len(), 64);
        assert!(token.chars().all(|c| c == '-' || c.is_ascii_hexdigit()));
        assert!(!token.chars().any(|c| c.is_ascii_lowercase()));
    }
}
