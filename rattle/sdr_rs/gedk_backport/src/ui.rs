use gedk::prelude::*;

pub struct SdrDashboard {
    pub backend: &'static str,
    pub cic_order: usize,
    pub cic_decim: usize,
    pub last_agc_db: f32,
}

impl Default for SdrDashboard {
    fn default() -> Self {
        Self {
            backend: "rust",
            cic_order: 5,
            cic_decim: 8,
            last_agc_db: 0.0,
        }
    }
}

impl Render for SdrDashboard {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().child(format!(
            "sdr-rs [{}] CIC(Q={}, R={}) AGC={:.2} dB",
            self.backend, self.cic_order, self.cic_decim, self.last_agc_db
        ))
    }
}
