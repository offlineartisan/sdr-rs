#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RattleSelector {
    Rust,
    Downconvert,
    Cic,
    Fm,
    Agc,
    All,
    Opt,
}

impl RattleSelector {
    pub fn from_env() -> Self {
        match std::env::var("SDR_RS_RATTLE").ok().as_deref() {
            Some("downconvert") => Self::Downconvert,
            Some("cic") => Self::Cic,
            Some("fm") => Self::Fm,
            Some("agc") => Self::Agc,
            Some("all") => Self::All,
            Some("opt") => Self::Opt,
            _ => Self::Rust,
        }
    }

    pub fn use_downconvert(self) -> bool {
        matches!(self, Self::Downconvert | Self::All | Self::Opt)
    }

    pub fn use_cic_base(self) -> bool {
        matches!(self, Self::Cic | Self::All)
    }

    pub fn use_cic_opt(self) -> bool {
        matches!(self, Self::Opt)
    }

    pub fn use_fir_opt(self) -> bool {
        matches!(self, Self::Opt | Self::All)
    }

    pub fn use_fm(self) -> bool {
        matches!(self, Self::Fm | Self::All | Self::Opt)
    }

    pub fn use_agc_base(self) -> bool {
        matches!(self, Self::Agc | Self::All)
    }

    pub fn use_agc_opt(self) -> bool {
        matches!(self, Self::Opt)
    }
}

#[cfg(feature = "rattle")]
pub mod ffi {
    use crate::dsp::Iq;

    extern "C" {
        fn sdr_downconvert_fs4(x_ptr: *const u16, x_len: usize, y_ptr: *mut [i16; 2], y_len: usize);
        fn sdr_cic_i16_q5(
            x_ptr: *const i16,
            x_len: usize,
            r: usize,
            gain_shift: usize,
            intg: *mut [i32; 5],
            comb: *mut [i32; 6],
            y_ptr: *mut i16,
            y_len: usize,
        ) -> usize;
        fn sdr_fm_demod_f32(
            x_ptr: *const [f32; 2],
            x_len: usize,
            d: *mut [[f32; 2]; 3],
            y_ptr: *mut f32,
            y_len: usize,
        );
        fn sdr_agc_power_sum_f32(x_ptr: *const f32, x_len: usize) -> f32;
        fn sdr_opt_fir_f32_linear(
            hist_ptr: *const f64,
            hist_len: usize,
            taps_ptr: *const f64,
            taps_len: usize,
            decimate: usize,
            y_ptr: *mut f32,
            y_len: usize,
        );
        fn sdr_opt_fir_i16_linear(
            hist_ptr: *const i32,
            hist_len: usize,
            taps_ptr: *const i32,
            taps_len: usize,
            decimate: usize,
            y_ptr: *mut i16,
            y_len: usize,
        );
        fn sdr_opt_cic_i16_q5_r16(
            x_ptr: *const i16,
            x_len: usize,
            gain_shift: usize,
            intg: *mut [i32; 5],
            comb: *mut [i32; 6],
            y_ptr: *mut i16,
            y_len: usize,
        ) -> usize;
        fn sdr_opt_agc_power_sum_f32_ilp4(x_ptr: *const f32, x_len: usize) -> f32;
    }

    pub fn downconvert_fs4(x: &[u16], y: &mut [Iq<i16>]) {
        unsafe {
            sdr_downconvert_fs4(x.as_ptr(), x.len(), y.as_mut_ptr().cast(), y.len());
        }
    }

    pub fn cic_i16_q5(
        x: &[i16],
        r: usize,
        gain_shift: usize,
        intg: &mut [i32; 5],
        comb: &mut [i32; 6],
        y: &mut [i16],
    ) -> usize {
        unsafe {
            sdr_cic_i16_q5(
                x.as_ptr(),
                x.len(),
                r,
                gain_shift,
                intg as *mut [i32; 5],
                comb as *mut [i32; 6],
                y.as_mut_ptr(),
                y.len(),
            )
        }
    }

    pub fn opt_cic_i16_q5_r16(
        x: &[i16],
        gain_shift: usize,
        intg: &mut [i32; 5],
        comb: &mut [i32; 6],
        y: &mut [i16],
    ) -> usize {
        unsafe {
            sdr_opt_cic_i16_q5_r16(
                x.as_ptr(),
                x.len(),
                gain_shift,
                intg as *mut [i32; 5],
                comb as *mut [i32; 6],
                y.as_mut_ptr(),
                y.len(),
            )
        }
    }

    pub fn fm_demod_f32(x: &[Iq<f32>], d: &mut [Iq<f32>; 3], y: &mut [f32]) {
        unsafe {
            sdr_fm_demod_f32(
                x.as_ptr().cast(),
                x.len(),
                (d as *mut [Iq<f32>; 3]).cast(),
                y.as_mut_ptr(),
                y.len(),
            );
        }
    }

    pub fn agc_power_sum_f32(x: &[f32]) -> f32 {
        unsafe { sdr_agc_power_sum_f32(x.as_ptr(), x.len()) }
    }

    pub fn opt_agc_power_sum_f32_ilp4(x: &[f32]) -> f32 {
        unsafe { sdr_opt_agc_power_sum_f32_ilp4(x.as_ptr(), x.len()) }
    }

    pub fn opt_fir_f32_linear(hist: &[f64], taps: &[f64], decimate: usize, y: &mut [f32]) {
        unsafe {
            sdr_opt_fir_f32_linear(
                hist.as_ptr(),
                hist.len(),
                taps.as_ptr(),
                taps.len(),
                decimate,
                y.as_mut_ptr(),
                y.len(),
            );
        }
    }

    pub fn opt_fir_i16_linear(hist: &[i32], taps: &[i32], decimate: usize, y: &mut [i16]) {
        unsafe {
            sdr_opt_fir_i16_linear(
                hist.as_ptr(),
                hist.len(),
                taps.as_ptr(),
                taps.len(),
                decimate,
                y.as_mut_ptr(),
                y.len(),
            );
        }
    }
}
