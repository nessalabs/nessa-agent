
use alloc::vec;
use alloc::vec::Vec;

const NR: usize = 16;
#[cfg(target_arch = "aarch64")]
const MR: usize = 4;
#[cfg(not(target_arch = "aarch64"))]
const MR: usize = 2;
const MB: usize = 64;

pub struct Packed {
    pub n: usize,
    pub k: usize,
    data: Vec<f32>,
}

impl Packed {
    pub fn from_rows(b: &[f32], n: usize, k: usize) -> Packed {
        let mut data = vec![0.0; n.div_ceil(NR) * k * NR];
        for j in 0..n {
            let (panel, l) = (j / NR, j % NR);
            for (p, v) in b[j * k..(j + 1) * k].iter().enumerate() {
                data[(panel * k + p) * NR + l] = *v;
            }
        }
        Packed { n, k, data }
    }

    pub fn from_cols(b: &[f32], k: usize, n: usize) -> Packed {
        let mut data = vec![0.0; n.div_ceil(NR) * k * NR];
        for (p, row) in b.chunks_exact(n).enumerate() {
            for (j, v) in row.iter().enumerate() {
                data[((j / NR) * k + p) * NR + j % NR] = *v;
            }
        }
        Packed { n, k, data }
    }

    fn panel(&self, i: usize) -> &[f32] {
        &self.data[i * self.k * NR..(i + 1) * self.k * NR]
    }
}

pub fn gemm(a: &[f32], m: usize, b: &Packed, bias: Option<&[f32]>) -> Vec<f32> {
    let (n, k) = (b.n, b.k);
    assert!(a.len() >= m * k);
    let mut out = vec![0.0; m * n];
    let rows = if m < 2 * MB { m.max(1) } else { crate::par::block_rows(m, m).next_multiple_of(MR) };
    crate::par::chunks_mut(&mut out, rows * n, m * n * k, |i, out| {
        gemm_rows(&a[i * rows * k..(i * rows + out.len() / n.max(1)) * k], b, bias, out)
    });
    out
}

fn gemm_rows(a: &[f32], b: &Packed, bias: Option<&[f32]>, out: &mut [f32]) {
    let (n, k) = (b.n, b.k);
    let m = a.len() / k;
    let mut tile = [[0f32; NR]; MR];
    for i0 in (0..m).step_by(MB) {
        let i1 = (i0 + MB).min(m);
        for jp in 0..n.div_ceil(NR) {
            let panel = b.panel(jp);
            let j0 = jp * NR;
            let cols = NR.min(n - j0);
            let mut init = [0f32; NR];
            if let Some(bias) = bias {
                init[..cols].copy_from_slice(&bias[j0..j0 + cols]);
            }
            let mut i = i0;
            while i < i1 {
                let rows = MR.min(i1 - i);
                if rows == MR {
                    kernel::<MR>(&a[i * k..(i + MR) * k], k, panel, &init, &mut tile);
                } else {
                    for r in 0..rows {
                        let mut one = [[0f32; NR]; 1];
                        kernel::<1>(&a[(i + r) * k..(i + r + 1) * k], k, panel, &init, &mut one);
                        tile[r] = one[0];
                    }
                }
                for r in 0..rows {
                    out[(i + r) * n + j0..(i + r) * n + j0 + cols].copy_from_slice(&tile[r][..cols]);
                }
                i += rows;
            }
        }
    }
}

#[cfg(not(any(target_arch = "aarch64", all(target_arch = "arm", any(target_os = "android", target_os = "linux")))))]
#[inline(always)]
fn kernel<const R: usize>(a: &[f32], k: usize, panel: &[f32], init: &[f32; NR], out: &mut [[f32; NR]; R]) {
    let rows: [&[f32]; R] = core::array::from_fn(|r| &a[r * k..(r + 1) * k]);
    let mut acc = [*init; R];
    for (p, b) in panel[..k * NR].chunks_exact(NR).enumerate() {
        for r in 0..R {
            let x = rows[r][p];
            for l in 0..NR {
                acc[r][l] += x * b[l];
            }
        }
    }
    *out = acc;
}

#[cfg(all(target_arch = "arm", any(target_os = "android", target_os = "linux")))]
#[inline(always)]
#[allow(unsafe_code)]
fn kernel<const R: usize>(a: &[f32], k: usize, panel: &[f32], init: &[f32; NR], out: &mut [[f32; NR]; R]) {
    const { assert!(NR == 16 && (R == 1 || R == 2)) };
    assert!(a.len() >= R * k && panel.len() >= k * NR);
    if k == 0 {
        *out = [*init; R];
        return;
    }
    // SAFETY: ARMv7 NEON is enabled; pointers stay inside the asserted slices (k steps of 16 floats in panel, k floats per row in a).
    unsafe {
        if R == 2 {
            core::arch::asm!(
                "vld1.32 {{d0, d1, d2, d3}}, [{ip}]!",
                "vld1.32 {{d4, d5, d6, d7}}, [{ip}]",
                "vmov q4, q0",
                "vmov q5, q1",
                "vmov q6, q2",
                "vmov q7, q3",
                "2:",
                "vld1.32 {{d16, d17, d18, d19}}, [{bp}]!",
                "vld1.32 {{d20, d21, d22, d23}}, [{bp}]!",
                "vld1.32 {{d24[], d25[]}}, [{ap0}]!",
                "vld1.32 {{d26[], d27[]}}, [{ap1}]!",
                "vmla.f32 q0, q8, q12",
                "vmla.f32 q1, q9, q12",
                "vmla.f32 q2, q10, q12",
                "vmla.f32 q3, q11, q12",
                "vmla.f32 q4, q8, q13",
                "vmla.f32 q5, q9, q13",
                "vmla.f32 q6, q10, q13",
                "vmla.f32 q7, q11, q13",
                "subs {rem}, {rem}, #1",
                "bne 2b",
                "vst1.32 {{d0, d1, d2, d3}}, [{op0}]!",
                "vst1.32 {{d4, d5, d6, d7}}, [{op0}]",
                "vst1.32 {{d8, d9, d10, d11}}, [{op1}]!",
                "vst1.32 {{d12, d13, d14, d15}}, [{op1}]",
                ip = inout(reg) init.as_ptr() => _,
                bp = inout(reg) panel.as_ptr() => _,
                ap0 = inout(reg) a.as_ptr() => _,
                ap1 = inout(reg) a.as_ptr().add(k) => _,
                op0 = inout(reg) out[0].as_mut_ptr() => _,
                op1 = inout(reg) out[1].as_mut_ptr() => _,
                rem = inout(reg) k => _,
                out("q0") _, out("q1") _, out("q2") _, out("q3") _,
                out("q4") _, out("q5") _, out("q6") _, out("q7") _,
                out("q8") _, out("q9") _, out("q10") _, out("q11") _,
                out("q12") _, out("q13") _,
                options(nostack),
            );
        } else {
            core::arch::asm!(
                "vld1.32 {{d0, d1, d2, d3}}, [{ip}]!",
                "vld1.32 {{d4, d5, d6, d7}}, [{ip}]",
                "2:",
                "vld1.32 {{d16, d17, d18, d19}}, [{bp}]!",
                "vld1.32 {{d20, d21, d22, d23}}, [{bp}]!",
                "vld1.32 {{d24[], d25[]}}, [{ap0}]!",
                "vmla.f32 q0, q8, q12",
                "vmla.f32 q1, q9, q12",
                "vmla.f32 q2, q10, q12",
                "vmla.f32 q3, q11, q12",
                "subs {rem}, {rem}, #1",
                "bne 2b",
                "vst1.32 {{d0, d1, d2, d3}}, [{op0}]!",
                "vst1.32 {{d4, d5, d6, d7}}, [{op0}]",
                ip = inout(reg) init.as_ptr() => _,
                bp = inout(reg) panel.as_ptr() => _,
                ap0 = inout(reg) a.as_ptr() => _,
                op0 = inout(reg) out[0].as_mut_ptr() => _,
                rem = inout(reg) k => _,
                out("q0") _, out("q1") _, out("q2") _, out("q3") _,
                out("q8") _, out("q9") _, out("q10") _, out("q11") _,
                out("q12") _,
                options(nostack),
            );
        }
    }
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
#[allow(unsafe_code)]
fn kernel<const R: usize>(a: &[f32], k: usize, panel: &[f32], init: &[f32; NR], out: &mut [[f32; NR]; R]) {
    use core::arch::aarch64::{float32x4_t, vdupq_n_f32, vfmaq_f32, vld1q_f32, vst1q_f32};
    const { assert!(NR == 16) };
    assert!(a.len() >= R * k && panel.len() >= k * NR);
    // SAFETY: NEON is mandatory on aarch64; every load/store stays inside the slices checked above
    unsafe {
        let ip = init.as_ptr();
        let start: [float32x4_t; 4] = [vld1q_f32(ip), vld1q_f32(ip.add(4)), vld1q_f32(ip.add(8)), vld1q_f32(ip.add(12))];
        let mut acc = [start; R];
        let (ap, bp) = (a.as_ptr(), panel.as_ptr());
        for p in 0..k {
            let b = bp.add(p * NR);
            let (b0, b1, b2, b3) = (vld1q_f32(b), vld1q_f32(b.add(4)), vld1q_f32(b.add(8)), vld1q_f32(b.add(12)));
            for (r, acc) in acc.iter_mut().enumerate() {
                let x = vdupq_n_f32(*ap.add(r * k + p));
                acc[0] = vfmaq_f32(acc[0], b0, x);
                acc[1] = vfmaq_f32(acc[1], b1, x);
                acc[2] = vfmaq_f32(acc[2], b2, x);
                acc[3] = vfmaq_f32(acc[3], b3, x);
            }
        }
        for (o, acc) in out.iter_mut().zip(&acc) {
            for (j, v) in acc.iter().enumerate() {
                vst1q_f32(o.as_mut_ptr().add(4 * j), *v);
            }
        }
    }
}

