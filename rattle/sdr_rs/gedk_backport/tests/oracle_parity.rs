use sdr_rs_gedk::dsp::fir::firwin2;
use sdr_rs_gedk::{agc, Cic, Fir, FmDemod, Iq, RealFs4Downconverter};
use std::fs;
use std::path::PathBuf;

fn oracle_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../oracle")
        .join(rel)
}

fn read_u16(rel: &str) -> Vec<u16> {
    let b = fs::read(oracle_path(rel)).unwrap();
    b.chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect()
}

fn read_i16(rel: &str) -> Vec<i16> {
    let b = fs::read(oracle_path(rel)).unwrap();
    b.chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect()
}

fn read_i32(rel: &str) -> Vec<i32> {
    let b = fs::read(oracle_path(rel)).unwrap();
    b.chunks_exact(4)
        .map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

fn read_f32(rel: &str) -> Vec<f32> {
    let b = fs::read(oracle_path(rel)).unwrap();
    b.chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

fn read_f64(rel: &str) -> Vec<f64> {
    let b = fs::read(oracle_path(rel)).unwrap();
    b.chunks_exact(8)
        .map(|c| f64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
        .collect()
}

fn read_iq_i16(rel: &str) -> Vec<Iq<i16>> {
    let v = read_i16(rel);
    v.chunks_exact(2).map(|c| Iq::new(c[0], c[1])).collect()
}

fn read_iq_f32(rel: &str) -> Vec<Iq<f32>> {
    let v = read_f32(rel);
    v.chunks_exact(2).map(|c| Iq::new(c[0], c[1])).collect()
}

fn read_iq_f64(rel: &str) -> Vec<Iq<f64>> {
    let v = read_f64(rel);
    v.chunks_exact(2).map(|c| Iq::new(c[0], c[1])).collect()
}

fn assert_f32_close(name: &str, got: &[f32], exp: &[f32], max_ulp: u32) {
    assert_eq!(got.len(), exp.len(), "{name}: len mismatch");
    for (i, (&a, &b)) in got.iter().zip(exp.iter()).enumerate() {
        if a.is_infinite() && b.is_infinite() && a.is_sign_positive() == b.is_sign_positive() {
            continue;
        }
        assert!(
            a.is_finite() && b.is_finite(),
            "{name}[{i}]: non-finite got={a} exp={b}"
        );
        let diff = a.to_bits().abs_diff(b.to_bits());
        assert!(
            diff <= max_ulp,
            "{name}[{i}]: got={a} exp={b} ulp={diff} > {max_ulp}"
        );
    }
}

fn assert_f64_close(name: &str, got: &[f64], exp: &[f64], max_ulp: u64) {
    assert_eq!(got.len(), exp.len(), "{name}: len mismatch");
    for (i, (&a, &b)) in got.iter().zip(exp.iter()).enumerate() {
        assert!(
            a.is_finite() && b.is_finite(),
            "{name}[{i}]: non-finite got={a} exp={b}"
        );
        let diff = a.to_bits().abs_diff(b.to_bits());
        assert!(
            diff <= max_ulp,
            "{name}[{i}]: got={a} exp={b} ulp={diff} > {max_ulp}"
        );
    }
}

#[test]
fn parity_downconverter_all_6() {
    let dc = RealFs4Downconverter::new();
    for name in [
        "dc_rep",
        "dc_impulse",
        "dc_silence_mid",
        "dc_silence_zero",
        "dc_extreme",
        "dc_long",
    ] {
        let x = read_u16(&format!("inputs/{name}.bin"));
        let exp = read_iq_i16(&format!("golden/{name}.bin"));
        let got = dc.process(&x);
        assert_eq!(got, exp, "downconverter mismatch on {name}");
    }
}

#[test]
fn parity_cic_all_8() {
    for (name, q, r, bw) in [
        ("cic_i16_rep", 5, 8, 12),
        ("cic_i16_impulse", 5, 8, 12),
        ("cic_i16_silence", 5, 8, 12),
        ("cic_i16_extreme", 5, 8, 16),
        ("cic_i16_long", 5, 16, 12),
    ] {
        let x = read_i16(&format!("inputs/{name}.bin"));
        let exp = read_i16(&format!("golden/{name}.bin"));
        let mut cic = Cic::<i16>::new(q, r, bw);
        assert_eq!(cic.process(&x), exp, "cic mismatch on {name}");
    }
    for name in ["cic_ci16_rep", "cic_ci16_long"] {
        let x = read_iq_i16(&format!("inputs/{name}.bin"));
        let exp = read_iq_i16(&format!("golden/{name}.bin"));
        let mut cic = Cic::<Iq<i16>>::new(5, 16, 12);
        assert_eq!(cic.process(&x), exp, "cic mismatch on {name}");
    }
    {
        let x = read_i32("inputs/cic_i32_rep.bin");
        let exp = read_i32("golden/cic_i32_rep.bin");
        let mut cic = Cic::<i32>::new(2, 4, 20);
        assert_eq!(cic.process(&x), exp, "cic_i32_rep mismatch");
    }
}

#[test]
fn parity_fir_design_and_execution() {
    let f1 = Fir::<f32>::cic_compensator(63, 5, 16, 2);
    assert_f64_close(
        "fir_design_ciccomp63_f64",
        f1.taps(),
        &read_f64("golden/fir_design_ciccomp63_f64.bin"),
        4,
    );
    let f2 = Fir::<f32>::lowpass(31, 0.2);
    assert_f64_close(
        "fir_design_lowpass31_f64",
        f2.taps(),
        &read_f64("golden/fir_design_lowpass31_f64.bin"),
        4,
    );
    let f3 = Fir::<f32>::from_rcf(0.5, 5, 3);
    assert_f64_close(
        "fir_design_rcf_f64",
        f3.taps(),
        &read_f64("golden/fir_design_rcf_f64.bin"),
        4,
    );
    let mut gains = vec![0.0; 512];
    for g in &mut gains[..128] {
        *g = 1.0;
    }
    assert_f64_close(
        "fir_design_firwin2_31_f64",
        &firwin2(31, &gains),
        &read_f64("golden/fir_design_firwin2_31_f64.bin"),
        4,
    );

    let taps_f64 = read_f64("inputs/fir_taps_ciccomp63_f64.bin");
    let taps_i32 = read_i32("inputs/fir_taps_ciccomp63_i32.bin");

    for (name, dec) in [
        ("fir_f32_rep", 1),
        ("fir_f32_impulse", 1),
        ("fir_f32_silence", 1),
        ("fir_f32_extreme", 1),
        ("fir_f32_long", 1),
        ("fir_dec2_f32_rep", 2),
        ("fir_dec2_f32_impulse", 2),
        ("fir_dec2_f32_silence", 2),
        ("fir_dec2_f32_extreme", 2),
        ("fir_dec2_f32_long", 2),
    ] {
        let x = read_f32(&format!("inputs/{name}.bin"));
        let exp = read_f32(&format!("golden/{name}.bin"));
        let mut fir = Fir::<f32>::new(&taps_f64, dec, 1);
        assert_f32_close(name, &fir.process(&x), &exp, 0);
    }

    for name in [
        "fir_dec2_i16_rep",
        "fir_dec2_i16_impulse",
        "fir_dec2_i16_silence",
        "fir_dec2_i16_extreme",
        "fir_dec2_i16_long",
    ] {
        let x = read_i16(&format!("inputs/{name}.bin"));
        let exp = read_i16(&format!("golden/{name}.bin"));
        let mut fir = Fir::<i16>::new(&taps_i32, 2, 1);
        assert_eq!(fir.process(&x), exp, "fir_i16 mismatch on {name}");
    }

    {
        let x = read_iq_i16("inputs/fir_dec2_ci16_rep.bin");
        let exp = read_iq_i16("golden/fir_dec2_ci16_rep.bin");
        let mut fir = Fir::<Iq<i16>>::new(&taps_i32, 2, 1);
        assert_eq!(fir.process(&x), exp, "fir_dec2_ci16_rep mismatch");
    }

    {
        let x = read_iq_f32("inputs/fir_dec2_cf32_long.bin");
        let exp = read_iq_f32("golden/fir_dec2_cf32_long.bin");
        let mut fir = Fir::<Iq<f32>>::new(&taps_f64, 2, 1);
        let got = fir.process(&x);
        assert_eq!(got.len(), exp.len());
        for (i, (a, b)) in got.iter().zip(exp.iter()).enumerate() {
            assert_eq!(a.re.to_bits(), b.re.to_bits(), "cf32_long[{i}].re");
            assert_eq!(a.im.to_bits(), b.im.to_bits(), "cf32_long[{i}].im");
        }
    }

    {
        let x = read_f32("inputs/fir_resamp_stream_f32.bin");
        let taps = read_f64("inputs/fir_taps_resamp21_f64.bin");
        let exp = read_f32("golden/fir_resamp_stream_f32.bin");
        let mut fir = Fir::<f32>::new(&taps, 2, 3);
        let mut got = Vec::new();
        let mut off = 0;
        for sz in [101, 203, 307, 413] {
            got.extend_from_slice(&fir.process(&x[off..off + sz]));
            off += sz;
        }
        assert_f32_close("fir_resamp_stream_f32", &got, &exp, 0);
    }
}

#[test]
fn parity_fm_and_agc() {
    for name in [
        "fm_f32_rep",
        "fm_f32_impulse",
        "fm_f32_silence",
        "fm_f32_extreme",
        "fm_f32_long",
    ] {
        let x = read_iq_f32(&format!("inputs/{name}.bin"));
        let exp = read_f32(&format!("golden/{name}.bin"));
        let mut fm = FmDemod::<f32>::new();
        assert_f32_close(name, &fm.process(&x), &exp, 0);
    }
    {
        let x = read_iq_f64("inputs/fm_f64_rep.bin");
        let exp = read_f64("golden/fm_f64_rep.bin");
        let mut fm = FmDemod::<f64>::new();
        assert_f64_close("fm_f64_rep", &fm.process(&x), &exp, 0);
    }
    for name in ["fm_i16_rep", "fm_i16_extreme"] {
        let x = read_iq_i16(&format!("inputs/{name}.bin"));
        let exp = read_i16(&format!("golden/{name}.bin"));
        let mut fm = FmDemod::<i16>::new();
        assert_eq!(fm.process(&x), exp, "fm_i16 mismatch on {name}");
    }
    for (name, a, r) in [
        ("agc_f32_rep", 0.5_f32, 0.25_f32),
        ("agc_f32_impulse", 0.5, 1.0),
        ("agc_f32_silence", 0.5, 1.0),
        ("agc_f32_extreme", 0.25, 1.0),
        ("agc_f32_long", 0.3, 0.5),
    ] {
        let x = read_f32(&format!("inputs/{name}.bin"));
        let exp = read_f32(&format!("golden/{name}.bin"));
        assert_f32_close(name, &[agc(&x, a, r)], &exp, 0);
    }
    for (name, a, r) in [
        ("agc_cf32_rep", 0.5_f32, 0.25_f32),
        ("agc_cf32_long", 0.3, 0.5),
    ] {
        let x = read_iq_f32(&format!("inputs/{name}.bin"));
        let exp = read_f32(&format!("golden/{name}.bin"));
        assert_f32_close(name, &[agc(&x, a, r)], &exp, 0);
    }
    for (name, a, r) in [
        ("agc_i16_rep", 0.5_f32, 0.25_f32),
        ("agc_i16_extreme", 1.0, 1.0),
    ] {
        let x = read_i16(&format!("inputs/{name}.bin"));
        let exp = read_f32(&format!("golden/{name}.bin"));
        assert_f32_close(name, &[agc(&x, a, r)], &exp, 0);
    }
    {
        let x = read_iq_i16("inputs/agc_ci16_rep.bin");
        let exp = read_f32("golden/agc_ci16_rep.bin");
        assert_f32_close("agc_ci16_rep", &[agc(&x, 0.5, 0.25)], &exp, 0);
    }
}
