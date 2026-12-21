use sdr_rs_gedk::orig_dsp;
use sdr_rs_gedk::{agc, Cic, Fir, FmDemod, Iq, RealFs4Downconverter};
use std::fs;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

fn oracle_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../oracle")
        .join(rel)
}

fn read_u16(rel: &str) -> Vec<u16> {
    fs::read(oracle_path(rel))
        .unwrap()
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect()
}

fn read_i16(rel: &str) -> Vec<i16> {
    fs::read(oracle_path(rel))
        .unwrap()
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect()
}

fn read_i32(rel: &str) -> Vec<i32> {
    fs::read(oracle_path(rel))
        .unwrap()
        .chunks_exact(4)
        .map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

fn read_f32(rel: &str) -> Vec<f32> {
    fs::read(oracle_path(rel))
        .unwrap()
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

fn read_f64(rel: &str) -> Vec<f64> {
    fs::read(oracle_path(rel))
        .unwrap()
        .chunks_exact(8)
        .map(|c| f64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
        .collect()
}

fn stats(samples: &[f64]) -> (f64, f64, f64) {
    let mut s = samples.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let med = s[s.len() / 2];
    let p99 = s[(s.len() * 99) / 100];
    let min = s[0];
    (med, p99, min)
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn shuffle<T>(&mut self, xs: &mut [T]) {
        for i in (1..xs.len()).rev() {
            let j = (self.next() as usize) % (i + 1);
            xs.swap(i, j);
        }
    }
}

fn main() {
    let dc_in = read_u16("inputs/dc_long.bin");
    let cic_in = read_i16("inputs/cic_i16_long.bin");
    let fir_f32_in = read_f32("inputs/fir_f32_long.bin");
    let fir_taps_f64 = read_f64("inputs/fir_taps_ciccomp63_f64.bin");
    let fir_i16_in = read_i16("inputs/fir_dec2_i16_long.bin");
    let fir_taps_i32 = read_i32("inputs/fir_taps_ciccomp63_i32.bin");
    let fm_in_cur: Vec<Iq<f32>> = read_f32("inputs/fm_f32_long.bin")
        .chunks_exact(2)
        .map(|c| Iq::new(c[0], c[1]))
        .collect();
    let fm_in_orig: Vec<orig_dsp::Iq<f32>> = fm_in_cur
        .iter()
        .map(|q| orig_dsp::Iq::new(q.re, q.im))
        .collect();
    let agc_in = read_f32("inputs/agc_f32_long.bin");

    let rounds = 41usize;
    let seed = 0x5D2_2026_0301u64;
    let mut rng = Rng(seed);

    #[cfg(feature = "rattle")]
    let variants = ["gedk-rust-orig", "gedk-rattle-opt", "gedk-rust-backport"];
    #[cfg(not(feature = "rattle"))]
    let variants = ["gedk-rust-orig", "gedk-rust-backport"];

    let mut csv = String::from("round,workload,variant,us\n");
    let mut results: Vec<(&str, &str, Vec<f64>)> = Vec::new();
    let workloads = [
        "downconverter_65k",
        "cic_i16_q5_r16_65k",
        "fir_f32_63t_65k",
        "fir_dec2_i16_63t_65k",
        "fm_demod_f32_65k",
        "agc_f32_65k",
    ];
    for &w in &workloads {
        for &v in &variants {
            results.push((w, v, Vec::with_capacity(rounds)));
        }
    }

    let run_one = |w: &str, v: &str| {
        if v == "gedk-rust-orig" {
            match w {
                "downconverter_65k" => {
                    let dc = orig_dsp::RealFs4Downconverter::new();
                    black_box(dc.process(black_box(&dc_in)));
                }
                "cic_i16_q5_r16_65k" => {
                    let mut cic = orig_dsp::Cic::<i16>::new(5, 16, 12);
                    black_box(cic.process(black_box(&cic_in)));
                }
                "fir_f32_63t_65k" => {
                    let mut fir = orig_dsp::Fir::<f32>::new(&fir_taps_f64, 1, 1);
                    black_box(fir.process(black_box(&fir_f32_in)));
                }
                "fir_dec2_i16_63t_65k" => {
                    let mut fir = orig_dsp::Fir::<i16>::new(&fir_taps_i32, 2, 1);
                    black_box(fir.process(black_box(&fir_i16_in)));
                }
                "fm_demod_f32_65k" => {
                    let mut fm = orig_dsp::FmDemod::<f32>::new();
                    black_box(fm.process(black_box(&fm_in_orig)));
                }
                "agc_f32_65k" => {
                    black_box(orig_dsp::agc(black_box(&agc_in), 0.3, 0.5));
                }
                _ => unreachable!(),
            }
            return;
        }
        if v == "gedk-rattle-opt" {
            std::env::set_var("SDR_RS_RATTLE", "opt");
        } else {
            std::env::set_var("SDR_RS_RATTLE", "rust");
        }
        match w {
            "downconverter_65k" => {
                let dc = RealFs4Downconverter::new();
                black_box(dc.process(black_box(&dc_in)));
            }
            "cic_i16_q5_r16_65k" => {
                let mut cic = Cic::<i16>::new(5, 16, 12);
                black_box(cic.process(black_box(&cic_in)));
            }
            "fir_f32_63t_65k" => {
                let mut fir = Fir::<f32>::new(&fir_taps_f64, 1, 1);
                black_box(fir.process(black_box(&fir_f32_in)));
            }
            "fir_dec2_i16_63t_65k" => {
                let mut fir = Fir::<i16>::new(&fir_taps_i32, 2, 1);
                black_box(fir.process(black_box(&fir_i16_in)));
            }
            "fm_demod_f32_65k" => {
                let mut fm = FmDemod::<f32>::new();
                black_box(fm.process(black_box(&fm_in_cur)));
            }
            "agc_f32_65k" => {
                black_box(agc(black_box(&agc_in), 0.3, 0.5));
            }
            _ => unreachable!(),
        }
    };

    // Warmup
    for _ in 0..5 {
        for &w in &workloads {
            for &v in &variants {
                run_one(w, v);
            }
        }
    }

    let mut order: Vec<usize> = (0..variants.len()).collect();
    for r in 0..rounds {
        for (wi, &w) in workloads.iter().enumerate() {
            rng.shuffle(&mut order);
            for &vi in &order {
                let v = variants[vi];
                let t0 = Instant::now();
                run_one(w, v);
                let us = t0.elapsed().as_secs_f64() * 1e6;
                csv.push_str(&format!("{r},{w},{v},{us:.3}\n"));
                results[wi * variants.len() + vi].2.push(us);
            }
        }
    }

    let bench_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../bench");
    fs::create_dir_all(&bench_dir).unwrap();
    fs::write(bench_dir.join("timings.csv"), &csv).unwrap();

    let mut json = format!(
        "{{\n  \"library\": \"sdr_rs\",\n  \"seed\": {seed},\n  \"rounds\": {rounds},\n  \"workloads\": [\n"
    );
    for (idx, (w, v, vals)) in results.iter().enumerate() {
        let (med, p99, min) = stats(vals);
        println!("{w:24} {v:20} median={med:9.2} us  p99={p99:9.2} us  min={min:9.2} us");
        let comma = if idx + 1 < results.len() { "," } else { "" };
        json.push_str(&format!(
            "    {{\"workload\": \"{w}\", \"variant\": \"{v}\", \"median_us\": {med:.3}, \"p99_us\": {p99:.3}, \"min_us\": {min:.3}}}{comma}\n"
        ));
    }
    json.push_str("  ]\n}\n");
    fs::write(bench_dir.join("run.json"), &json).unwrap();
}
