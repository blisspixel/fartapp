//! Pure safe Rust RFC 8032 Ed25519 digital signatures (`#![forbid(unsafe_code)]`,
//! using only `sha2::Sha512` from the audited dependency allowlist).
//!
//! Enforces strict canonical point decoding (`y < p`, no `-0` with sign bit 1,
//! valid curve equation), strict scalar canonicality (`0 <= S < L`), small-order
//! public key rejection (`[8]A != I`), and cofactorless RFC 8032 verification
//! `[S]B == R + [k]A`.

use sha2::{Digest, Sha512};

/// Field element mod `p = 2^255 - 19` as 16 signed 16-bit limbs.
type Fe = [i64; 16];

/// Extended twisted Edwards point `(X, Y, Z, T)` with `x = X/Z, y = Y/Z, x*y = T/Z`.
#[derive(Clone, Copy, Debug)]
struct Point {
    x: Fe,
    y: Fe,
    z: Fe,
    t: Fe,
}

const FE_ZERO: Fe = [0; 16];
const FE_ONE: Fe = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// Group order `L = 2^252 + 27742317777372353535851937790883648493` (little-endian).
const L_BYTES: [u8; 32] = [
    0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, 0xd6, 0x9c, 0xf7, 0xa2, 0xde, 0xf9, 0xde, 0x14,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10,
];

/// `(p - 1) / 4` in little-endian bytes for computing `sqrt(-1) = 2^((p-1)/4) mod p`.
const P_MINUS_1_OVER_4_BE: [u8; 32] = [
    0x1f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xfb,
];

fn fe_from_i64(v: i64) -> Fe {
    let mut o = [0_i64; 16];
    o[0] = v;
    fe_carry(&mut o);
    fe_carry(&mut o);
    o
}

fn fe_carry(o: &mut Fe) {
    for i in 0..16 {
        o[i] += 1_i64 << 16;
        let c = o[i] >> 16;
        let next = if i < 15 { i + 1 } else { 0 };
        o[next] += (c - 1) + if i == 15 { 37 * (c - 1) } else { 0 };
        o[i] -= c << 16;
    }
}

fn fe_add(a: &Fe, b: &Fe) -> Fe {
    let mut o = [0_i64; 16];
    for i in 0..16 {
        o[i] = a[i] + b[i];
    }
    o
}

fn fe_sub(a: &Fe, b: &Fe) -> Fe {
    let mut o = [0_i64; 16];
    for i in 0..16 {
        o[i] = a[i] - b[i];
    }
    o
}

fn fe_mul(a: &Fe, b: &Fe) -> Fe {
    let mut t = [0_i64; 31];
    for i in 0..16 {
        for j in 0..16 {
            t[i + j] += a[i] * b[j];
        }
    }
    for i in 0..15 {
        t[i] += 38 * t[i + 16];
    }
    let mut o = [0_i64; 16];
    o.copy_from_slice(&t[..16]);
    fe_carry(&mut o);
    fe_carry(&mut o);
    fe_carry(&mut o);
    o
}

fn fe_sq(a: &Fe) -> Fe {
    fe_mul(a, a)
}

fn fe_cswap(p: &mut Fe, q: &mut Fe, b: i64) {
    let mask = !(b - 1);
    for i in 0..16 {
        let t = mask & (p[i] ^ q[i]);
        p[i] ^= t;
        q[i] ^= t;
    }
}

fn fe_pack(n: &Fe) -> [u8; 32] {
    let mut t = *n;
    fe_carry(&mut t);
    fe_carry(&mut t);
    fe_carry(&mut t);
    let mut m = [0_i64; 16];
    for _ in 0..2 {
        m[0] = t[0] - 0xffed;
        for i in 1..15 {
            m[i] = t[i] - 0xffff - ((m[i - 1] >> 16) & 1);
            m[i - 1] &= 0xffff;
        }
        m[15] = t[15] - 0x7fff - ((m[14] >> 16) & 1);
        let b = (m[15] >> 16) & 1;
        m[14] &= 0xffff;
        fe_cswap(&mut t, &mut m, 1 - b);
    }
    let mut out = [0_u8; 32];
    for i in 0..16 {
        out[2 * i] = (t[i] & 0xff) as u8;
        out[2 * i + 1] = ((t[i] >> 8) & 0xff) as u8;
    }
    out
}

/// Unpack a 255-bit field coordinate (`y`), returning `None` if `y >= p`.
fn fe_unpack_canonical(bytes: &[u8; 32]) -> Option<Fe> {
    let mut o = [0_i64; 16];
    for i in 0..16 {
        o[i] = (bytes[2 * i] as i64) + ((bytes[2 * i + 1] as i64) << 8);
    }
    o[15] &= 0x7fff;
    // Reject non-canonical values >= p = 2^255 - 19.
    let all_mid_ones = (1..15).all(|i| o[i] == 0xffff);
    if o[15] == 0x7fff && all_mid_ones && o[0] >= 0xffed {
        return None;
    }
    Some(o)
}

fn fe_pow_be(base: &Fe, exp_be: &[u8; 32]) -> Fe {
    let mut r = FE_ONE;
    for &byte in exp_be {
        for bit in (0..8).rev() {
            r = fe_sq(&r);
            if ((byte >> bit) & 1) == 1 {
                r = fe_mul(&r, base);
            }
        }
    }
    r
}

fn fe_inv(z: &Fe) -> Fe {
    let mut c = *z;
    for a in (0..=253).rev() {
        c = fe_sq(&c);
        if a != 2 && a != 4 {
            c = fe_mul(&c, z);
        }
    }
    c
}

fn fe_pow2523(z: &Fe) -> Fe {
    let mut c = *z;
    for a in (0..=250).rev() {
        c = fe_sq(&c);
        if a != 1 {
            c = fe_mul(&c, z);
        }
    }
    c
}

fn fe_d() -> Fe {
    let num = fe_from_i64(-121_665);
    let den = fe_from_i64(121_666);
    fe_mul(&num, &fe_inv(&den))
}

fn fe_sqrt_minus_one() -> Fe {
    let two = fe_from_i64(2);
    fe_pow_be(&two, &P_MINUS_1_OVER_4_BE)
}

fn point_identity() -> Point {
    Point {
        x: FE_ZERO,
        y: FE_ONE,
        z: FE_ONE,
        t: FE_ZERO,
    }
}

fn point_cswap(p: &mut Point, q: &mut Point, b: i64) {
    fe_cswap(&mut p.x, &mut q.x, b);
    fe_cswap(&mut p.y, &mut q.y, b);
    fe_cswap(&mut p.z, &mut q.z, b);
    fe_cswap(&mut p.t, &mut q.t, b);
}

fn point_add(p: &Point, q: &Point, d2: &Fe) -> Point {
    let y_minus_x_1 = fe_sub(&p.y, &p.x);
    let y_minus_x_2 = fe_sub(&q.y, &q.x);
    let a = fe_mul(&y_minus_x_1, &y_minus_x_2);

    let y_plus_x_1 = fe_add(&p.y, &p.x);
    let y_plus_x_2 = fe_add(&q.y, &q.x);
    let b = fe_mul(&y_plus_x_1, &y_plus_x_2);

    let t_prod = fe_mul(&p.t, &q.t);
    let c = fe_mul(&t_prod, d2);

    let z_prod = fe_mul(&p.z, &q.z);
    let d = fe_add(&z_prod, &z_prod);

    let e = fe_sub(&b, &a);
    let f = fe_sub(&d, &c);
    let g = fe_add(&d, &c);
    let h = fe_add(&b, &a);

    Point {
        x: fe_mul(&e, &f),
        y: fe_mul(&g, &h),
        z: fe_mul(&f, &g),
        t: fe_mul(&e, &h),
    }
}

fn point_pack(p: &Point) -> [u8; 32] {
    let zi = fe_inv(&p.z);
    let tx = fe_mul(&p.x, &zi);
    let ty = fe_mul(&p.y, &zi);
    let mut r = fe_pack(&ty);
    let xb = fe_pack(&tx);
    r[31] ^= (xb[0] & 1) << 7;
    r
}

fn point_unpack(bytes: &[u8; 32], d: &Fe, i_const: &Fe) -> Option<Point> {
    let y = fe_unpack_canonical(bytes)?;
    let x_sign = (bytes[31] >> 7) & 1;

    let y2 = fe_sq(&y);
    let u = fe_sub(&y2, &FE_ONE); // y^2 - 1
    let v = fe_add(&fe_mul(&y2, d), &FE_ONE); // d*y^2 + 1

    let v3 = fe_mul(&fe_sq(&v), &v);
    let v7 = fe_mul(&fe_sq(&v3), &v);
    let uv7 = fe_mul(&u, &v7);
    let mut x = fe_mul(&fe_mul(&u, &v3), &fe_pow2523(&uv7));

    let u_bytes = fe_pack(&u);
    let vx2 = fe_mul(&v, &fe_sq(&x));
    if fe_pack(&vx2) != u_bytes {
        x = fe_mul(&x, i_const);
        let vx2_alt = fe_mul(&v, &fe_sq(&x));
        if fe_pack(&vx2_alt) != u_bytes {
            return None;
        }
    }

    let mut x_bytes = fe_pack(&x);
    if x_bytes == [0_u8; 32] && x_sign == 1 {
        return None;
    }
    if (x_bytes[0] & 1) != x_sign {
        x = fe_sub(&FE_ZERO, &x);
        x_bytes = fe_pack(&x);
        let _ = x_bytes;
    }

    Some(Point {
        x,
        y,
        z: FE_ONE,
        t: fe_mul(&x, &y),
    })
}

fn point_scalar_mult(s: &[u8; 32], base: &Point, d2: &Fe) -> Point {
    let mut p = point_identity();
    let mut q = *base;
    for byte_idx in (0..32).rev() {
        for bit_idx in (0..8).rev() {
            let b = ((s[byte_idx] >> bit_idx) & 1) as i64;
            point_cswap(&mut p, &mut q, b);
            q = point_add(&p, &q, d2);
            p = point_add(&p, &p, d2);
            point_cswap(&mut p, &mut q, b);
        }
    }
    p
}

fn point_base(d: &Fe, i_const: &Fe) -> Point {
    let four = fe_from_i64(4);
    let five_inv = fe_inv(&fe_from_i64(5));
    let by = fe_mul(&four, &five_inv);
    let mut b_bytes = fe_pack(&by);
    b_bytes[31] &= 0x7f; // positive (even) x_B
    point_unpack(&b_bytes, d, i_const).expect("RFC 8032 Ed25519 base point is valid")
}

fn is_small_order(p: &Point, d2: &Fe) -> bool {
    let p2 = point_add(p, p, d2);
    let p4 = point_add(&p2, &p2, d2);
    let p8 = point_add(&p4, &p4, d2);
    let packed = point_pack(&p8);
    let id_packed = point_pack(&point_identity());
    packed == id_packed
}

fn scalar_is_canonical(s: &[u8; 32]) -> bool {
    for i in (0..32).rev() {
        if s[i] < L_BYTES[i] {
            return true;
        }
        if s[i] > L_BYTES[i] {
            return false;
        }
    }
    false // equal to L is non-canonical
}

fn mod_l(x: &mut [i64; 64]) -> [u8; 32] {
    let mut r = [0_u8; 32];
    for i in (32..=63).rev() {
        let mut carry = 0_i64;
        for j in (i - 32)..(i - 12) {
            x[j] += carry - 16 * x[i] * (L_BYTES[j - (i - 32)] as i64);
            carry = (x[j] + 128) >> 8;
            x[j] -= carry << 8;
        }
        x[i - 12] += carry;
        x[i] = 0;
    }
    let mut carry = 0_i64;
    for j in 0..32 {
        x[j] += carry - (x[31] >> 4) * (L_BYTES[j] as i64);
        carry = x[j] >> 8;
        x[j] &= 255;
    }
    for j in 0..32 {
        x[j] -= carry * (L_BYTES[j] as i64);
    }
    for i in 0..32 {
        x[i + 1] += x[i] >> 8;
        r[i] = (x[i] & 255) as u8;
    }
    r
}

fn reduce_64(h: &[u8; 64]) -> [u8; 32] {
    let mut x = [0_i64; 64];
    for i in 0..64 {
        x[i] = h[i] as i64;
    }
    mod_l(&mut x)
}

/// Zero a mutable byte buffer with `black_box` to hinder dead-store elimination.
pub fn zeroize_bytes(buf: &mut [u8]) {
    buf.fill(0);
    std::hint::black_box(buf);
}

/// Derive the 32-byte Ed25519 public key from a 32-byte private seed per RFC 8032 §5.1.5.
pub fn derive_public_key(seed: &[u8; 32]) -> [u8; 32] {
    let d = fe_d();
    let d2 = fe_add(&d, &d);
    let i_const = fe_sqrt_minus_one();
    let base = point_base(&d, &i_const);

    let mut h: [u8; 64] = Sha512::digest(seed).into();
    let mut s = [0_u8; 32];
    s.copy_from_slice(&h[..32]);
    s[0] &= 248;
    s[31] &= 127;
    s[31] |= 64;

    let a_pt = point_scalar_mult(&s, &base, &d2);
    zeroize_bytes(&mut s);
    zeroize_bytes(&mut h);
    point_pack(&a_pt)
}

/// Sign `message` with a 32-byte private seed per RFC 8032 §5.1.6.
pub fn sign_ed25519(seed: &[u8; 32], message: &[u8]) -> [u8; 64] {
    let d = fe_d();
    let d2 = fe_add(&d, &d);
    let i_const = fe_sqrt_minus_one();
    let base = point_base(&d, &i_const);

    let mut h: [u8; 64] = Sha512::digest(seed).into();
    let mut s = [0_u8; 32];
    s.copy_from_slice(&h[..32]);
    s[0] &= 248;
    s[31] &= 127;
    s[31] |= 64;
    let a_pub = point_pack(&point_scalar_mult(&s, &base, &d2));

    let mut r_hasher = Sha512::new();
    r_hasher.update(&h[32..64]);
    r_hasher.update(message);
    let mut r_digest: [u8; 64] = r_hasher.finalize().into();
    let mut r_scalar = reduce_64(&r_digest);
    let r_pt = point_scalar_mult(&r_scalar, &base, &d2);
    let r_bytes = point_pack(&r_pt);

    let mut k_hasher = Sha512::new();
    k_hasher.update(r_bytes);
    k_hasher.update(a_pub);
    k_hasher.update(message);
    let k_digest: [u8; 64] = k_hasher.finalize().into();
    let k_scalar = reduce_64(&k_digest);

    // S = (r + k * s) mod L
    let mut x = [0_i64; 64];
    for i in 0..32 {
        x[i] = r_scalar[i] as i64;
    }
    for i in 0..32 {
        for j in 0..32 {
            x[i + j] += (k_scalar[i] as i64) * (s[j] as i64);
        }
    }
    let s_bytes = mod_l(&mut x);

    zeroize_bytes(&mut s);
    zeroize_bytes(&mut h);
    zeroize_bytes(&mut r_digest);
    zeroize_bytes(&mut r_scalar);
    x.fill(0);
    std::hint::black_box(&mut x);

    let mut sig = [0_u8; 64];
    sig[..32].copy_from_slice(&r_bytes);
    sig[32..].copy_from_slice(&s_bytes);
    sig
}

/// Return `true` iff `pubkey` decodes canonically onto the Ed25519 curve and is not a small-order point.
pub fn is_valid_public_key(pubkey: &[u8; 32]) -> bool {
    let d = fe_d();
    let d2 = fe_add(&d, &d);
    let i_const = fe_sqrt_minus_one();
    let Some(a_pt) = point_unpack(pubkey, &d, &i_const) else {
        return false;
    };
    !is_small_order(&a_pt, &d2)
}

/// Strictly verify an RFC 8032 Ed25519 signature (`[S]B == R + [k]A`).
pub fn verify_ed25519(pubkey: &[u8; 32], message: &[u8], signature: &[u8; 64]) -> bool {
    let mut r_bytes = [0_u8; 32];
    let mut s_bytes = [0_u8; 32];
    r_bytes.copy_from_slice(&signature[..32]);
    s_bytes.copy_from_slice(&signature[32..]);

    if !scalar_is_canonical(&s_bytes) {
        return false;
    }

    let d = fe_d();
    let d2 = fe_add(&d, &d);
    let i_const = fe_sqrt_minus_one();

    let Some(a_pt) = point_unpack(pubkey, &d, &i_const) else {
        return false;
    };
    if is_small_order(&a_pt, &d2) {
        return false;
    }
    let Some(r_pt) = point_unpack(&r_bytes, &d, &i_const) else {
        return false;
    };

    let mut k_hasher = Sha512::new();
    k_hasher.update(r_bytes);
    k_hasher.update(pubkey);
    k_hasher.update(message);
    let k_digest: [u8; 64] = k_hasher.finalize().into();
    let k_scalar = reduce_64(&k_digest);

    let base = point_base(&d, &i_const);
    let lhs = point_scalar_mult(&s_bytes, &base, &d2);
    let k_a = point_scalar_mult(&k_scalar, &a_pt, &d2);
    let rhs = point_add(&r_pt, &k_a, &d2);

    point_pack(&lhs) == point_pack(&rhs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_hex<const N: usize>(hex: &str) -> [u8; N] {
        assert_eq!(hex.len(), N * 2);
        let mut out = [0_u8; N];
        for (i, byte) in out.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap();
        }
        out
    }

    fn encode_hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn rfc8032_section_7_1_test_vectors_and_malleability_checks() {
        // RFC 8032 §7.1 TEST 1 (empty message)
        let sk1: [u8; 32] =
            decode_hex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60");
        let pk1: [u8; 32] =
            decode_hex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
        let sig1: [u8; 64] = decode_hex(
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155\
             5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        );
        assert_eq!(derive_public_key(&sk1), pk1);
        assert_eq!(encode_hex(&sign_ed25519(&sk1, b"")), encode_hex(&sig1));
        assert!(verify_ed25519(&pk1, b"", &sig1));
        assert!(!verify_ed25519(&pk1, b"x", &sig1));

        // RFC 8032 §7.1 TEST 2 ("r" = 0x72)
        let sk2: [u8; 32] =
            decode_hex("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb");
        let pk2: [u8; 32] =
            decode_hex("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c");
        let sig2: [u8; 64] = decode_hex(
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da\
             085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
        );
        assert_eq!(derive_public_key(&sk2), pk2);
        assert_eq!(sign_ed25519(&sk2, &[0x72]), sig2);
        assert!(verify_ed25519(&pk2, &[0x72], &sig2));

        // RFC 8032 §7.1 TEST 3 (2-byte 0xaf82)
        let sk3: [u8; 32] =
            decode_hex("c5aa8df43f9f837bedb7442f31dcb7b166d38535076f094b85ce3a2e0b4458f7");
        let pk3: [u8; 32] =
            decode_hex("fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025");
        let sig3: [u8; 64] = decode_hex(
            "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac\
             18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a",
        );
        assert_eq!(derive_public_key(&sk3), pk3);
        assert_eq!(sign_ed25519(&sk3, &[0xaf, 0x82]), sig3);
        assert!(verify_ed25519(&pk3, &[0xaf, 0x82], &sig3));

        // RFC 8032 §7.1 TEST SHA(abc)
        let sk_abc: [u8; 32] =
            decode_hex("833fe62409237b9d62ec77587520911e9a759cec1d19755b7da901b96dca3d42");
        let pk_abc: [u8; 32] =
            decode_hex("ec172b93ad5e563bf4932c70e1245034c35467ef2efd4d64ebf819683467e2bf");
        let msg_abc: [u8; 64] = decode_hex(
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
             2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f",
        );
        let sig_abc: [u8; 64] = decode_hex(
            "dc2a4459e7369633a52b1bf277839a00201009a3efbf3ecb69bea2186c26b589\
             09351fc9ac90b3ecfdfbc7c66431e0303dca179c138ac17ad9bef1177331a704",
        );
        assert_eq!(derive_public_key(&sk_abc), pk_abc);
        assert_eq!(sign_ed25519(&sk_abc, &msg_abc), sig_abc);
        assert!(verify_ed25519(&pk_abc, &msg_abc, &sig_abc));

        // Wrong key refuses
        assert!(!verify_ed25519(&pk2, b"", &sig1));

        // Tampered signature (single bit flip in R and in S) refuses
        let mut bad_r = sig1;
        bad_r[0] ^= 0x01;
        assert!(!verify_ed25519(&pk1, b"", &bad_r));
        let mut bad_s = sig1;
        bad_s[32] ^= 0x01;
        assert!(!verify_ed25519(&pk1, b"", &bad_s));

        // Non-canonical S == L or S >= L refuses
        let mut non_canon_s = sig1;
        non_canon_s[32..].copy_from_slice(&L_BYTES);
        assert!(!verify_ed25519(&pk1, b"", &non_canon_s));

        // Small-order public key (identity) refuses
        let id_pk: [u8; 32] =
            decode_hex("0100000000000000000000000000000000000000000000000000000000000000");
        assert!(!verify_ed25519(&id_pk, b"", &sig1));

        // Non-canonical y >= p refuses (y = p = 2^255 - 19: 0xed, 0xff*14, 0x7f)
        let non_canon_pk: [u8; 32] =
            decode_hex("edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f");
        assert!(!verify_ed25519(&non_canon_pk, b"", &sig1));
        assert!(!is_valid_public_key(&non_canon_pk));
        assert!(!is_valid_public_key(&id_pk));
        assert!(is_valid_public_key(&pk1));

        // 1024-byte multi-roundtrip signature check + NUMS reserved slot point check
        let long_msg: Vec<u8> = (0..1024).map(|i| ((i * 73 + 19) & 0xff) as u8).collect();
        let long_sig = sign_ed25519(&sk1, &long_msg);
        assert!(verify_ed25519(&pk1, &long_msg, &long_sig));
        let mut flipped_long = long_msg.clone();
        flipped_long[1023] ^= 0x80;
        assert!(!verify_ed25519(&pk1, &flipped_long, &long_sig));

        // Find & verify first SHA-256 NUMS point for "fartapp-reserved-offline-tuf-root-v1"
        use sha2::Sha256;
        let base_nums: [u8; 32] = Sha256::digest(b"fartapp-reserved-offline-tuf-root-v1").into();
        let mut candidate = base_nums;
        candidate[31] &= 0x7f;
        let nums_pk = (0u8..=255)
            .find_map(|bump| {
                let mut c = candidate;
                c[0] = c[0].wrapping_add(bump);
                is_valid_public_key(&c).then_some(c)
            })
            .expect("NUMS point exists");
        eprintln!("NUMS_RESERVED_ROOT_PUBKEY={}", encode_hex(&nums_pk));
    }
}
