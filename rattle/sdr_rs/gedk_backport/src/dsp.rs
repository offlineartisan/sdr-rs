use std::f64::consts::PI;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Iq<T> {
    pub re: T,
    pub im: T,
}

impl<T> Iq<T> {
    #[inline]
    pub const fn new(re: T, im: T) -> Self {
        Self { re, im }
    }
}

pub mod downconverter {
    use super::Iq;

    #[derive(Default, Clone, Copy)]
    pub struct RealFs4Downconverter;

    impl RealFs4Downconverter {
        pub fn new() -> Self {
            Self
        }

        pub fn process(&self, x: &[u16]) -> Vec<Iq<i16>> {
            assert_eq!(x.len() % 4, 0);
            let mut y = vec![Iq::new(0i16, 0i16); x.len()];
            self.process_into(x, &mut y);
            y
        }

        pub fn process_into(&self, x: &[u16], y: &mut [Iq<i16>]) {
            assert_eq!(x.len() % 4, 0);
            assert_eq!(x.len(), y.len());
            #[cfg(feature = "rattle")]
            if crate::rattle_bridge::RattleSelector::from_env().use_downconvert() {
                crate::rattle_bridge::ffi::downconvert_fs4(x, y);
                return;
            }
            for (xc, yc) in x.chunks_exact(4).zip(y.chunks_exact_mut(4)) {
                let s0 = (xc[0] & 0x0FFF) as i16;
                let s1 = (xc[1] & 0x0FFF) as i16;
                let s2 = (xc[2] & 0x0FFF) as i16;
                let s3 = (xc[3] & 0x0FFF) as i16;
                yc[0] = Iq::new(s0 - 2048, 0);
                yc[1] = Iq::new(0, 2048 - s1);
                yc[2] = Iq::new(2048 - s2, 0);
                yc[3] = Iq::new(0, s3 - 2048);
            }
        }
    }
}

pub mod cic {
    use super::Iq;

    pub trait CicSample: Copy {
        type Reg: Copy;
        fn zero_reg() -> Self::Reg;
        fn check_width(q: usize, r: usize, bw: usize);
        fn add(a: Self::Reg, b: Self::Reg) -> Self::Reg;
        fn sub(a: Self::Reg, b: Self::Reg) -> Self::Reg;
        fn to_reg(x: Self) -> Self::Reg;
        fn from_out(out: Self::Reg, gain_shift: usize) -> Self;
        fn process_q5_fast(
            _x: &[Self],
            _r: usize,
            _gain_shift: usize,
            _intg: &mut [Self::Reg],
            _comb: &mut [Self::Reg],
        ) -> Option<Vec<Self>> {
            None
        }
    }

    macro_rules! impl_cic_scalar {
        ($t:ty, $tt:ty, $bw_t:expr, $bw_tt:expr) => {
            impl CicSample for $t {
                type Reg = $tt;
                #[inline]
                fn zero_reg() -> $tt {
                    0
                }
                #[inline]
                fn check_width(q: usize, r: usize, bw: usize) {
                    let bw = bw as f32;
                    assert!(bw <= $bw_t as f32);
                    assert!(bw + ((q as f32) * (r as f32).log2()).ceil() <= $bw_tt as f32);
                }
                #[inline]
                fn add(a: $tt, b: $tt) -> $tt {
                    a.wrapping_add(b)
                }
                #[inline]
                fn sub(a: $tt, b: $tt) -> $tt {
                    a.wrapping_sub(b)
                }
                #[inline]
                fn to_reg(x: $t) -> $tt {
                    x as $tt
                }
                #[inline]
                fn from_out(out: $tt, gain_shift: usize) -> $t {
                    (out >> gain_shift) as $t
                }
            }
        };
    }

    macro_rules! impl_cic_complex {
        ($t:ty, $tt:ty, $bw_t:expr, $bw_tt:expr) => {
            impl CicSample for Iq<$t> {
                type Reg = Iq<$tt>;
                #[inline]
                fn zero_reg() -> Iq<$tt> {
                    Iq::new(0, 0)
                }
                #[inline]
                fn check_width(q: usize, r: usize, bw: usize) {
                    let bw = bw as f32;
                    assert!(bw <= $bw_t as f32);
                    assert!(bw + ((q as f32) * (r as f32).log2()).ceil() <= $bw_tt as f32);
                }
                #[inline]
                fn add(a: Iq<$tt>, b: Iq<$tt>) -> Iq<$tt> {
                    Iq::new(a.re.wrapping_add(b.re), a.im.wrapping_add(b.im))
                }
                #[inline]
                fn sub(a: Iq<$tt>, b: Iq<$tt>) -> Iq<$tt> {
                    Iq::new(a.re.wrapping_sub(b.re), a.im.wrapping_sub(b.im))
                }
                #[inline]
                fn to_reg(x: Iq<$t>) -> Iq<$tt> {
                    Iq::new(x.re as $tt, x.im as $tt)
                }
                #[inline]
                fn from_out(out: Iq<$tt>, shift: usize) -> Iq<$t> {
                    Iq::new((out.re >> shift) as $t, (out.im >> shift) as $t)
                }
            }
        };
    }

    impl_cic_scalar!(i8, i16, 8, 16);
    impl_cic_complex!(i8, i16, 8, 16);
    impl CicSample for i16 {
        type Reg = i32;
        #[inline]
        fn zero_reg() -> i32 {
            0
        }
        #[inline]
        fn check_width(q: usize, r: usize, bw: usize) {
            let bw = bw as f32;
            assert!(bw <= 16.0);
            assert!(bw + ((q as f32) * (r as f32).log2()).ceil() <= 32.0);
        }
        #[inline]
        fn add(a: i32, b: i32) -> i32 {
            a.wrapping_add(b)
        }
        #[inline]
        fn sub(a: i32, b: i32) -> i32 {
            a.wrapping_sub(b)
        }
        #[inline]
        fn to_reg(x: i16) -> i32 {
            x as i32
        }
        #[inline]
        fn from_out(out: i32, gain_shift: usize) -> i16 {
            (out >> gain_shift) as i16
        }
        fn process_q5_fast(
            x: &[i16],
            r: usize,
            gain_shift: usize,
            intg: &mut [i32],
            comb: &mut [i32],
        ) -> Option<Vec<i16>> {
            if intg.len() != 5 || comb.len() != 6 || gain_shift >= 32 {
                return None;
            }
            let ylen = x.len() / r;
            let mut y = vec![0i16; ylen];
            #[allow(unused_mut)]
            let mut i_arr = [intg[0], intg[1], intg[2], intg[3], intg[4]];
            #[allow(unused_mut)]
            let mut c_arr = [comb[0], comb[1], comb[2], comb[3], comb[4], comb[5]];
            #[cfg(feature = "rattle")]
            {
                let sel = crate::rattle_bridge::RattleSelector::from_env();
                if sel.use_cic_opt() && r == 16 {
                    crate::rattle_bridge::ffi::opt_cic_i16_q5_r16(
                        x, gain_shift, &mut i_arr, &mut c_arr, &mut y,
                    );
                    intg.copy_from_slice(&i_arr);
                    comb.copy_from_slice(&c_arr);
                    return Some(y);
                } else if sel.use_cic_base() || sel.use_cic_opt() {
                    crate::rattle_bridge::ffi::cic_i16_q5(
                        x, r, gain_shift, &mut i_arr, &mut c_arr, &mut y,
                    );
                    intg.copy_from_slice(&i_arr);
                    comb.copy_from_slice(&c_arr);
                    return Some(y);
                }
            }
            // Bucket-A pure-Rust backport: register-carried Q=5 integrators & combs
            let (mut i0, mut i1, mut i2, mut i3, mut i4) =
                (i_arr[0], i_arr[1], i_arr[2], i_arr[3], i_arr[4]);
            let (mut c0, mut c1, mut c2, mut c3, mut c4, mut c5) =
                (c_arr[0], c_arr[1], c_arr[2], c_arr[3], c_arr[4], c_arr[5]);
            for (k, chunk) in x.chunks_exact(r).enumerate() {
                for &s in chunk {
                    i0 = i0.wrapping_add(s as i32);
                    i1 = i1.wrapping_add(i0);
                    i2 = i2.wrapping_add(i1);
                    i3 = i3.wrapping_add(i2);
                    i4 = i4.wrapping_add(i3);
                }
                let s0 = i4.wrapping_sub(c0);
                let s1 = s0.wrapping_sub(c1);
                let s2 = s1.wrapping_sub(c2);
                let s3 = s2.wrapping_sub(c3);
                let s4 = s3.wrapping_sub(c4);
                c0 = i4;
                c1 = s0;
                c2 = s1;
                c3 = s2;
                c4 = s3;
                c5 = s4;
                y[k] = (c5 >> gain_shift) as i16;
            }
            intg.copy_from_slice(&[i0, i1, i2, i3, i4]);
            comb.copy_from_slice(&[c0, c1, c2, c3, c4, c5]);
            Some(y)
        }
    }
    impl_cic_complex!(i16, i32, 16, 32);
    impl_cic_scalar!(i32, i64, 32, 64);
    impl_cic_complex!(i32, i64, 32, 64);

    pub struct Cic<T: CicSample> {
        pub q: usize,
        pub r: usize,
        pub intg: Vec<T::Reg>,
        pub comb: Vec<T::Reg>,
        pub gain_shift: usize,
    }

    impl<T: CicSample> Cic<T> {
        pub fn new(q: usize, r: usize, bw: usize) -> Self {
            T::check_width(q, r, bw);
            let gain_shift = (q as f32 * (r as f32).log2()).ceil() as usize;
            Self {
                q,
                r,
                intg: vec![T::zero_reg(); q],
                comb: vec![T::zero_reg(); q + 1],
                gain_shift,
            }
        }

        pub fn process(&mut self, x: &[T]) -> Vec<T> {
            assert!(self.q > 0 && self.r > 0);
            assert_eq!(self.intg.len(), self.q);
            assert_eq!(self.comb.len(), self.q + 1);
            assert_eq!(x.len() % self.r, 0);
            if self.q == 5 {
                if let Some(y) =
                    T::process_q5_fast(x, self.r, self.gain_shift, &mut self.intg, &mut self.comb)
                {
                    return y;
                }
            }
            let ylen = x.len() / self.r;
            let mut y = Vec::with_capacity(ylen);
            let q = self.q;
            let r = self.r;
            let gain_shift = self.gain_shift;
            for k in 0..ylen {
                for o in 0..r {
                    self.intg[0] = T::add(self.intg[0], T::to_reg(x[k * r + o]));
                    for l in 1..q {
                        self.intg[l] = T::add(self.intg[l], self.intg[l - 1]);
                    }
                }
                for rev in 0..=q {
                    let l = q - rev;
                    let mut val = self.intg[q - 1];
                    for m in 0..l {
                        val = T::sub(val, self.comb[m]);
                    }
                    self.comb[l] = val;
                }
                y.push(T::from_out(self.comb[q], gain_shift));
            }
            y
        }
    }
}

pub mod fir {
    use super::{Iq, PI};

    pub trait FirTap: Copy {
        fn zero_tap() -> Self;
        fn to_f64(self) -> f64;
        fn from_f64(v: f64) -> Self;
    }

    impl FirTap for i16 {
        fn zero_tap() -> Self {
            0
        }
        fn to_f64(self) -> f64 {
            self as f64
        }
        fn from_f64(v: f64) -> Self {
            v as i16
        }
    }
    impl FirTap for i32 {
        fn zero_tap() -> Self {
            0
        }
        fn to_f64(self) -> f64 {
            self as f64
        }
        fn from_f64(v: f64) -> Self {
            v as i32
        }
    }
    impl FirTap for i64 {
        fn zero_tap() -> Self {
            0
        }
        fn to_f64(self) -> f64 {
            self as f64
        }
        fn from_f64(v: f64) -> Self {
            v as i64
        }
    }
    impl FirTap for f64 {
        fn zero_tap() -> Self {
            0.0
        }
        fn to_f64(self) -> f64 {
            self
        }
        fn from_f64(v: f64) -> Self {
            v
        }
    }

    pub trait FirSample: Copy {
        type Acc: Copy;
        type Tap: FirTap;
        fn zero_acc() -> Self::Acc;
        fn gain(interpolate: usize) -> Self::Tap;
        fn to_acc(x: Self) -> Self::Acc;
        fn mac(acc: Self::Acc, delay: Self::Acc, tap: Self::Tap) -> Self::Acc;
        fn from_acc(acc: Self::Acc, gain: Self::Tap) -> Self;
        fn process_linear_fast(
            _x: &[Self],
            _taps: &[Self::Tap],
            _decimate: usize,
            _delay: &mut [Self::Acc],
            _delay_idx: &mut isize,
        ) -> Option<Vec<Self>> {
            None
        }
    }

    macro_rules! impl_fir_scalar {
        ($t:ty, $tt:ty, $zero:expr, $tapsum:expr) => {
            impl FirSample for $t {
                type Acc = $tt;
                type Tap = $tt;
                #[inline]
                fn zero_acc() -> $tt {
                    $zero
                }
                #[inline]
                fn gain(interpolate: usize) -> $tt {
                    $tapsum / interpolate as $tt
                }
                #[inline]
                fn to_acc(x: $t) -> $tt {
                    x as $tt
                }
                #[inline]
                fn mac(acc: $tt, delay: $tt, tap: $tt) -> $tt {
                    acc + delay * tap
                }
                #[inline]
                fn from_acc(acc: $tt, gain: $tt) -> $t {
                    (acc / gain) as $t
                }
            }
        };
    }

    macro_rules! impl_fir_complex {
        ($t:ty, $tt:ty, $zero:expr, $tapsum:expr) => {
            impl FirSample for Iq<$t> {
                type Acc = Iq<$tt>;
                type Tap = $tt;
                #[inline]
                fn zero_acc() -> Iq<$tt> {
                    Iq::new($zero, $zero)
                }
                #[inline]
                fn gain(interpolate: usize) -> $tt {
                    $tapsum / interpolate as $tt
                }
                #[inline]
                fn to_acc(x: Iq<$t>) -> Iq<$tt> {
                    Iq::new(x.re as $tt, x.im as $tt)
                }
                #[inline]
                fn mac(acc: Iq<$tt>, delay: Iq<$tt>, tap: $tt) -> Iq<$tt> {
                    Iq::new(acc.re + delay.re * tap, acc.im + delay.im * tap)
                }
                #[inline]
                fn from_acc(acc: Iq<$tt>, gain: $tt) -> Iq<$t> {
                    Iq::new((acc.re / gain) as $t, (acc.im / gain) as $t)
                }
            }
        };
    }

    impl_fir_scalar!(i8, i16, 0, 1i16 << 7);
    impl_fir_complex!(i8, i16, 0, 1i16 << 7);
    impl FirSample for i16 {
        type Acc = i32;
        type Tap = i32;
        #[inline]
        fn zero_acc() -> i32 {
            0
        }
        #[inline]
        fn gain(interpolate: usize) -> i32 {
            (1i32 << 15) / interpolate as i32
        }
        #[inline]
        fn to_acc(x: i16) -> i32 {
            x as i32
        }
        #[inline]
        fn mac(acc: i32, delay: i32, tap: i32) -> i32 {
            acc + delay * tap
        }
        #[inline]
        fn from_acc(acc: i32, gain: i32) -> i16 {
            (acc / gain) as i16
        }
        fn process_linear_fast(
            x: &[i16],
            taps: &[i32],
            decimate: usize,
            delay: &mut [i32],
            delay_idx: &mut isize,
        ) -> Option<Vec<i16>> {
            let ntaps = taps.len();
            if ntaps == 0 || decimate == 0 || x.len() % decimate != 0 {
                return None;
            }
            let nout = x.len() / decimate;
            let pad = ntaps - 1;
            let mut hist = Vec::with_capacity(pad + x.len());
            // Unpack previous `pad` samples from ring buffer oldest-first
            let split = (*delay_idx + 1) as usize;
            for j in (0..pad).rev() {
                let idx = (split + j) % ntaps;
                hist.push(delay[idx]);
            }
            for &s in x {
                hist.push(s as i32);
            }
            let mut y = vec![0i16; nout];
            let shifted = &hist[(decimate - 1)..];
            #[cfg(feature = "rattle")]
            let used_rattle = {
                if crate::rattle_bridge::RattleSelector::from_env().use_fir_opt() {
                    crate::rattle_bridge::ffi::opt_fir_i16_linear(shifted, taps, decimate, &mut y);
                    true
                } else {
                    false
                }
            };
            #[cfg(not(feature = "rattle"))]
            let used_rattle = false;
            if !used_rattle {
                // Bucket-A pure-Rust backport: linear history + 4-output register-blocked dot
                let gain = 32768i32;
                let mut o = 0usize;
                while o + 4 <= nout {
                    let b0 = o * decimate + ntaps - 1;
                    let b1 = b0 + decimate;
                    let b2 = b0 + 2 * decimate;
                    let b3 = b0 + 3 * decimate;
                    let (mut a0, mut a1, mut a2, mut a3) = (0i32, 0i32, 0i32, 0i32);
                    for k in 0..ntaps {
                        let t = taps[k];
                        a0 = a0.wrapping_add(shifted[b0 - k].wrapping_mul(t));
                        a1 = a1.wrapping_add(shifted[b1 - k].wrapping_mul(t));
                        a2 = a2.wrapping_add(shifted[b2 - k].wrapping_mul(t));
                        a3 = a3.wrapping_add(shifted[b3 - k].wrapping_mul(t));
                    }
                    y[o] = (a0 / gain) as i16;
                    y[o + 1] = (a1 / gain) as i16;
                    y[o + 2] = (a2 / gain) as i16;
                    y[o + 3] = (a3 / gain) as i16;
                    o += 4;
                }
                while o < nout {
                    let b0 = o * decimate + ntaps - 1;
                    let mut a0 = 0i32;
                    for k in 0..ntaps {
                        a0 = a0.wrapping_add(shifted[b0 - k].wrapping_mul(taps[k]));
                    }
                    y[o] = (a0 / gain) as i16;
                    o += 1;
                }
            }
            // Write trailing `ntaps` samples back to ring buffer (delay[0] = newest)
            let total = hist.len();
            for j in 0..ntaps {
                delay[j] = if total > j { hist[total - 1 - j] } else { 0 };
            }
            *delay_idx = (ntaps - 1) as isize;
            Some(y)
        }
    }
    impl_fir_complex!(i16, i32, 0, 1i32 << 15);
    impl_fir_scalar!(i32, i64, 0, 1i64 << 31);
    impl_fir_complex!(i32, i64, 0, 1i64 << 31);
    impl FirSample for f32 {
        type Acc = f64;
        type Tap = f64;
        #[inline]
        fn zero_acc() -> f64 {
            0.0
        }
        #[inline]
        fn gain(interpolate: usize) -> f64 {
            1.0 / interpolate as f64
        }
        #[inline]
        fn to_acc(x: f32) -> f64 {
            x as f64
        }
        #[inline]
        fn mac(acc: f64, delay: f64, tap: f64) -> f64 {
            acc + delay * tap
        }
        #[inline]
        fn from_acc(acc: f64, gain: f64) -> f32 {
            (acc / gain) as f32
        }
        fn process_linear_fast(
            x: &[f32],
            taps: &[f64],
            decimate: usize,
            delay: &mut [f64],
            delay_idx: &mut isize,
        ) -> Option<Vec<f32>> {
            let ntaps = taps.len();
            if ntaps == 0 || decimate == 0 || x.len() % decimate != 0 {
                return None;
            }
            let nout = x.len() / decimate;
            let pad = ntaps - 1;
            let mut hist = Vec::with_capacity(pad + x.len());
            let split = (*delay_idx + 1) as usize;
            for j in (0..pad).rev() {
                let idx = (split + j) % ntaps;
                hist.push(delay[idx]);
            }
            for &s in x {
                hist.push(s as f64);
            }
            let mut y = vec![0.0f32; nout];
            let shifted = &hist[(decimate - 1)..];
            #[cfg(feature = "rattle")]
            let used_rattle = {
                if crate::rattle_bridge::RattleSelector::from_env().use_fir_opt() {
                    crate::rattle_bridge::ffi::opt_fir_f32_linear(shifted, taps, decimate, &mut y);
                    true
                } else {
                    false
                }
            };
            #[cfg(not(feature = "rattle"))]
            let used_rattle = false;
            if !used_rattle {
                // Bucket-A pure-Rust backport: linear history + 4-output register-blocked dot
                let mut o = 0usize;
                while o + 4 <= nout {
                    let b0 = o * decimate + ntaps - 1;
                    let b1 = b0 + decimate;
                    let b2 = b0 + 2 * decimate;
                    let b3 = b0 + 3 * decimate;
                    let (mut a0, mut a1, mut a2, mut a3) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
                    for k in 0..ntaps {
                        let t = taps[k];
                        a0 += shifted[b0 - k] * t;
                        a1 += shifted[b1 - k] * t;
                        a2 += shifted[b2 - k] * t;
                        a3 += shifted[b3 - k] * t;
                    }
                    y[o] = a0 as f32;
                    y[o + 1] = a1 as f32;
                    y[o + 2] = a2 as f32;
                    y[o + 3] = a3 as f32;
                    o += 4;
                }
                while o < nout {
                    let b0 = o * decimate + ntaps - 1;
                    let mut a0 = 0.0f64;
                    for k in 0..ntaps {
                        a0 += shifted[b0 - k] * taps[k];
                    }
                    y[o] = a0 as f32;
                    o += 1;
                }
            }
            let total = hist.len();
            for j in 0..ntaps {
                delay[j] = if total > j { hist[total - 1 - j] } else { 0.0 };
            }
            *delay_idx = (ntaps - 1) as isize;
            Some(y)
        }
    }
    impl_fir_complex!(f32, f64, 0.0, 1.0);

    pub struct Fir<T: FirSample> {
        taps: Vec<T::Tap>,
        tap_idx: isize,
        delay: Vec<T::Acc>,
        delay_idx: isize,
        leftover: usize,
        decimate: usize,
        interpolate: usize,
    }

    impl<T: FirSample> Fir<T> {
        pub fn new(taps: &[T::Tap], decimate: usize, interpolate: usize) -> Self {
            assert!(!taps.is_empty());
            let mut taps = taps.to_vec();
            if taps.len() % interpolate != 0 {
                let pad = interpolate - (taps.len() % interpolate);
                taps.resize(taps.len() + pad, T::Tap::zero_tap());
            }
            let n_delay = taps.len() / interpolate;
            Self {
                taps,
                tap_idx: interpolate as isize - 1,
                delay: vec![T::zero_acc(); n_delay],
                delay_idx: 0,
                leftover: 0,
                decimate,
                interpolate,
            }
        }

        pub fn from_gains(
            n_taps: usize,
            gains: &[f64],
            decimate: usize,
            interpolate: usize,
        ) -> Self {
            let taps = firwin2(n_taps, gains);
            let taps = quantise_taps::<T::Tap>(&taps, T::gain(1));
            Self::new(&taps, decimate, interpolate)
        }

        pub fn cic_compensator(n_taps: usize, q: usize, r: usize, decimate: usize) -> Self {
            let q = q as i32;
            let r = r as f64;
            let mut h: Vec<f64> = (0..512)
                .map(|x| {
                    let f = x as f64 / (16.0_f64 * 512.0_f64);
                    ((PI * f * r).sin() / (r * (PI * f).sin()))
                        .abs()
                        .powi(q)
                        .recip()
                })
                .collect();
            h[0] = 1.0;
            h[511] = 0.0;
            if decimate > 1 {
                for slot in &mut h[(512 / decimate - 51 / decimate)..512] {
                    *slot = 0.0;
                }
            }
            Self::from_gains(n_taps, &h, decimate, 1)
        }

        pub fn from_rcf(b: f64, t: usize, w: usize) -> Self {
            assert!((0.0..=1.0).contains(&b));
            let t = t as isize;
            let w = w as isize;
            let mut taps = Vec::with_capacity((2 * t * w + 1) as usize);
            for i in (-t * w)..=(t * w) {
                let x = i as f64 / t as f64;
                let y = if i == 0 {
                    1.0
                } else if i % t == 0 {
                    0.0
                } else {
                    let mut v = (PI * x).sin() / (PI * x);
                    v *= (PI * b * x).cos();
                    v / (1.0 - 4.0 * b * b * x * x)
                };
                taps.push(y);
            }
            let taps = quantise_taps::<T::Tap>(&taps, T::gain(1));
            Self::new(&taps, 1, 1)
        }

        pub fn lowpass(n_taps: usize, cutoff: f64) -> Self {
            let fc = (512.0 * 2.0 * cutoff) as usize;
            let mut gains = vec![0.0; 512];
            for g in &mut gains[..fc] {
                *g = 1.0;
            }
            Self::from_gains(n_taps, &gains, 1, 1)
        }

        pub fn taps(&self) -> &[T::Tap] {
            &self.taps
        }

        pub fn process(&mut self, x: &[T]) -> Vec<T> {
            if x.is_empty() {
                return Vec::new();
            }
            if self.interpolate == 1 && self.leftover == 0 {
                if let Some(y) = T::process_linear_fast(
                    x,
                    &self.taps,
                    self.decimate,
                    &mut self.delay,
                    &mut self.delay_idx,
                ) {
                    return y;
                }
            }
            let ylen = (x.len() * self.interpolate + self.leftover) / self.decimate;
            let mut y = Vec::with_capacity(ylen);
            let decimate = self.decimate as isize;
            let interpolate = self.interpolate as isize;
            let mut tickstart = self.leftover as isize;
            let mut delay_idx = self.delay_idx;
            let mut tap_idx = self.tap_idx;
            let delay_len = self.delay.len() as isize;
            let mut in_idx = 0usize;
            let gain = T::gain(self.interpolate);

            'outputs: loop {
                for tick in tickstart..decimate {
                    tickstart = 0;
                    tap_idx += 1;
                    if tap_idx == interpolate {
                        tap_idx = 0;
                        if in_idx == x.len() {
                            tap_idx = interpolate - 1;
                            self.leftover = tick as usize;
                            break 'outputs;
                        }
                        self.delay[delay_idx as usize] = T::to_acc(x[in_idx]);
                        in_idx += 1;
                        delay_idx -= 1;
                        if delay_idx == -1 {
                            delay_idx = delay_len - 1;
                        }
                    }
                }

                let mut acc = T::zero_acc();
                let mut t_pos = tap_idx as usize;
                let step = self.interpolate;
                let split = (delay_idx + 1) as usize;
                for idx in split..self.delay.len() {
                    acc = T::mac(acc, self.delay[idx], self.taps[t_pos]);
                    t_pos += step;
                }
                for idx in 0..split {
                    acc = T::mac(acc, self.delay[idx], self.taps[t_pos]);
                    t_pos += step;
                }
                y.push(T::from_acc(acc, gain));
            }
            self.delay_idx = delay_idx;
            self.tap_idx = tap_idx;
            y
        }
    }

    pub fn firwin2(n_taps: usize, gains: &[f64]) -> Vec<f64> {
        assert!(n_taps > 0 && gains.len() == 512);
        if n_taps % 2 == 0 {
            assert_eq!(gains[511], 0.0);
        }
        let mut gainsc: Vec<Iq<f64>> = gains
            .iter()
            .enumerate()
            .map(|(idx, &g)| {
                let r = g.hypot(0.0);
                let mut p = 0.0_f64.atan2(g);
                p += -(n_taps as f64 - 1.0) / 2.0 * PI * (idx as f64) / 512.0;
                Iq::new(r * p.cos(), r * p.sin())
            })
            .collect();
        let no2 = gainsc.len() - 1;
        for n in 1..no2 {
            let c = gainsc[no2 - n];
            gainsc.push(Iq::new(c.re, -c.im));
        }
        let n_big = gainsc.len();
        let mut taps = Vec::with_capacity(n_taps);
        for k in 0..n_taps {
            let mut re = 0.0f64;
            for (n, c) in gainsc.iter().enumerate() {
                let f = 2.0 * PI * (k as f64) * (n as f64) / (n_big as f64);
                let wr = f.cos();
                let wi = -f.sin();
                // dft(conj(gainsc)): (c.re, -c.im) * (wr, wi) -> real = c.re*wr + c.im*wi
                re += c.re * wr + c.im * wi;
            }
            let h = re / (n_big as f64);
            let w = 0.54 - 0.46 * (2.0 * PI * k as f64 / (n_taps as f64 - 1.0)).cos();
            taps.push(h * w);
        }
        taps
    }

    pub fn quantise_taps<T: FirTap>(taps: &[f64], total: T) -> Vec<T> {
        let sum: f64 = taps.iter().fold(0.0, |acc, &x| acc + x);
        let scale = total.to_f64() / sum;
        taps.iter().map(|&t| T::from_f64(t * scale)).collect()
    }
}

pub mod fm {
    use super::Iq;

    pub trait FmSample: Copy {
        type Reg: Copy;
        fn zero_reg() -> Self::Reg;
        fn to_reg(x: Iq<Self>) -> Iq<Self::Reg>;
        fn step_out(d0: Iq<Self::Reg>, d1: Iq<Self::Reg>, d2: Iq<Self::Reg>) -> Self;
        fn process_block_fast(_x: &[Iq<Self>], _d: &mut [Iq<Self::Reg>; 3]) -> Option<Vec<Self>> {
            None
        }
    }

    macro_rules! impl_fm_fixed {
        ($t:ty, $tt:ty, $shift:expr) => {
            impl FmSample for $t {
                type Reg = $tt;
                #[inline]
                fn zero_reg() -> $tt {
                    0
                }
                #[inline]
                fn to_reg(x: Iq<$t>) -> Iq<$tt> {
                    Iq::new(x.re as $tt, x.im as $tt)
                }
                #[inline]
                fn step_out(d0: Iq<$tt>, d1: Iq<$tt>, d2: Iq<$tt>) -> $t {
                    let top = d1.re * (d0.im - d2.im) - d1.im * (d0.re - d2.re);
                    let bottom = (d1.re * d1.re + d1.im * d1.im) >> $shift;
                    if bottom == 0 {
                        top as $t
                    } else {
                        (top / bottom) as $t
                    }
                }
            }
        };
    }

    macro_rules! impl_fm_float {
        ($t:ty) => {
            impl FmSample for $t {
                type Reg = $t;
                #[inline]
                fn zero_reg() -> $t {
                    0.0
                }
                #[inline]
                fn to_reg(x: Iq<$t>) -> Iq<$t> {
                    x
                }
                #[inline]
                fn step_out(d0: Iq<$t>, d1: Iq<$t>, d2: Iq<$t>) -> $t {
                    let top = d1.re * (d0.im - d2.im) - d1.im * (d0.re - d2.re);
                    let bottom = d1.re * d1.re + d1.im * d1.im;
                    if bottom == 0.0 {
                        top
                    } else {
                        top / bottom
                    }
                }
            }
        };
    }

    impl_fm_fixed!(i8, i16, 6);
    impl_fm_fixed!(i16, i32, 14);
    impl_fm_fixed!(i32, i64, 30);
    impl FmSample for f32 {
        type Reg = f32;
        #[inline]
        fn zero_reg() -> f32 {
            0.0
        }
        #[inline]
        fn to_reg(x: Iq<f32>) -> Iq<f32> {
            x
        }
        #[inline]
        fn step_out(d0: Iq<f32>, d1: Iq<f32>, d2: Iq<f32>) -> f32 {
            let top = d1.re * (d0.im - d2.im) - d1.im * (d0.re - d2.re);
            let bottom = d1.re * d1.re + d1.im * d1.im;
            if bottom == 0.0 {
                top
            } else {
                top / bottom
            }
        }
        fn process_block_fast(x: &[Iq<f32>], d: &mut [Iq<f32>; 3]) -> Option<Vec<f32>> {
            #[cfg(feature = "rattle")]
            if crate::rattle_bridge::RattleSelector::from_env().use_fm() {
                let mut y = vec![0.0f32; x.len()];
                crate::rattle_bridge::ffi::fm_demod_f32(x, d, &mut y);
                return Some(y);
            }
            let _ = (x, d);
            None
        }
    }
    impl_fm_float!(f64);

    pub struct FmDemod<T: FmSample> {
        pub d: [Iq<T::Reg>; 3],
    }

    impl<T: FmSample> Default for FmDemod<T> {
        fn default() -> Self {
            Self::new()
        }
    }

    impl<T: FmSample> FmDemod<T> {
        pub fn new() -> Self {
            let z = Iq::new(T::zero_reg(), T::zero_reg());
            Self { d: [z; 3] }
        }

        pub fn process(&mut self, x: &[Iq<T>]) -> Vec<T> {
            if let Some(y) = T::process_block_fast(x, &mut self.d) {
                return y;
            }
            let mut out = Vec::with_capacity(x.len());
            let mut d = self.d;
            for &sample in x {
                d[2] = d[1];
                d[1] = d[0];
                d[0] = T::to_reg(sample);
                out.push(T::step_out(d[0], d[1], d[2]));
            }
            self.d = d;
            out
        }
    }
}

pub mod agc {
    use super::Iq;

    pub trait AgcSample: Copy {
        fn power(&self) -> f32;
        fn sum_power_fast(_x: &[Self]) -> Option<f32> {
            None
        }
    }

    macro_rules! impl_agc {
        ($t:ty, $max:expr) => {
            impl AgcSample for $t {
                #[inline]
                fn power(&self) -> f32 {
                    (*self as f32 * *self as f32) / ($max * $max)
                }
            }
            impl AgcSample for Iq<$t> {
                #[inline]
                fn power(&self) -> f32 {
                    (self.im as f32 * self.im as f32 + self.re as f32 * self.re as f32)
                        / ($max * $max)
                }
            }
        };
    }

    impl_agc!(i8, (1u8 << 7) as f32);
    impl_agc!(i16, (1u16 << 15) as f32);
    impl_agc!(i32, (1u32 << 31) as f32);
    impl_agc!(i64, (1u64 << 63) as f32);
    impl AgcSample for f32 {
        #[inline]
        fn power(&self) -> f32 {
            *self * *self
        }
        fn sum_power_fast(x: &[f32]) -> Option<f32> {
            #[cfg(feature = "rattle")]
            {
                let sel = crate::rattle_bridge::RattleSelector::from_env();
                if sel.use_agc_base() || sel.use_agc_opt() {
                    return Some(crate::rattle_bridge::ffi::agc_power_sum_f32(x));
                }
            }
            let _ = x;
            None
        }
    }
    impl AgcSample for Iq<f32> {
        #[inline]
        fn power(&self) -> f32 {
            self.im * self.im + self.re * self.re
        }
    }
    impl_agc!(f64, 1.0_f32);

    pub fn agc<T: AgcSample>(x: &[T], a: f32, r: f32) -> f32 {
        let sum =
            T::sum_power_fast(x).unwrap_or_else(|| x.iter().fold(0.0_f32, |s, v| s + v.power()));
        let avg = sum / x.len() as f32;
        let err = 10.0 * r.log10() - 10.0 * avg.log10();
        a * err
    }
}

pub use agc::agc;
pub use cic::Cic;
pub use downconverter::RealFs4Downconverter;
pub use fir::Fir;
pub use fm::FmDemod;
