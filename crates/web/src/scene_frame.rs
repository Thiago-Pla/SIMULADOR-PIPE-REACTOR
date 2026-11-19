//! Traductor físico-visual para el visor 3D en WebAssembly.
//!
//! Transforma telemetría física (`TelemetrySample`, `RoomSnapshot`, `ReactorParams`)
//! en un cuadro visual interpolable (`SceneFrame`) para el motor gráfico Three.js
//! y para el HUD interactivo de inspección de componentes en Yew.

use common::protocol::dto::{BatchPhaseDto, ReactorType, RoomSnapshot, SimSpeed, TelemetrySample};
use pipe_core::model::ReactorParams;
use wasm_bindgen::JsValue;

/// Función de suavizado hermítico cúbico (*smoothstep*).
#[inline]
#[must_use]
pub fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    if (edge1 - edge0).abs() < 1e-9 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Garantiza que un valor `f64` sea finito; de lo contrario devuelve `default`.
/// Previene que un `NaN` rompa la igualdad `PartialEq` en los hooks de Yew.
#[inline]
#[must_use]
pub fn finite_or(val: f64, default: f64) -> f64 {
    if val.is_finite() { val } else { default }
}

/// Cuadro físico-visual inmutable e interpolable que alimenta a Three.js y al HUD 3D.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneFrame {
    pub reactor: ReactorType,
    pub epoch: u64,
    pub snap_immediate: bool,
    pub time_scale: f64,
    pub conversion: f64,
    pub ca_mol_m3: f64,
    pub cb_mol_m3: f64,
    pub ca0_mol_m3: f64,
    pub t0_k: f64,
    pub t_real_k: f64,
    pub t_meas_k: f64,
    pub t_sp_k: f64,
    pub tj_k: f64,
    pub valve_pct: f64,
    pub f_m3_s: f64,
    pub theta: f64,
    pub theta_j: f64,
    pub reaction_rate: f64,
    pub rate_norm: f64,
    pub q_gen_kw: f64,
    pub q_rem_kw: f64,
    pub runaway_risk: f64,
    pub boiling: f64,
    pub coolant_flow: f64,
    pub feed_flow: f64,
    pub residence_s: f64,
    pub fill_target: f64,
    pub agitator: f64,
    pub phase: Option<BatchPhaseDto>,
    pub stiffness: bool,
    pub axial_conv: Vec<f64>,
    pub axial_theta: Vec<f64>,
    pub hot_spot: Option<usize>,
    pub hot_spot_temp_k: f64,
}

impl SceneFrame {
    /// Construye un `SceneFrame` a partir de datos reales de telemetría y snapshot de la sala.
    #[must_use]
    pub fn from_live(
        reactor: ReactorType,
        s: &TelemetrySample,
        snap: Option<&RoomSnapshot>,
        speed: SimSpeed,
        params: &ReactorParams,
    ) -> Self {
        let time_scale = match speed {
            SimSpeed::Paused => 0.0,
            SimSpeed::X1 => 1.0,
            SimSpeed::X5 => 1.6,
            SimSpeed::X10 => 2.2,
            SimSpeed::X50 => 3.0,
        };

        let ca0_ref = snap.map_or(2000.0, |sn| {
            let v = finite_or(sn.ca0, 2000.0);
            if v > 10.0 { v } else { 2000.0 }
        });
        let cb0_ref = snap.map_or(ca0_ref, |sn| {
            let v = finite_or(sn.cb0, ca0_ref);
            if v > 10.0 { v } else { ca0_ref }
        });
        let t0_ref = snap.map_or(300.0, |sn| finite_or(sn.t0, 300.0));
        let f_in = if reactor == ReactorType::Batch {
            0.0
        } else {
            snap.map_or(0.01, |sn| finite_or(sn.f, 0.01).max(0.0))
        };

        let ca = finite_or(s.ca, 0.0).max(0.0);
        let cb = finite_or(s.cb, 0.0).max(0.0);
        let t_real = finite_or(s.t_real, 300.0).clamp(250.0, 550.0);
        let t_meas = finite_or(s.t_measured, t_real).clamp(250.0, 550.0);
        let t_sp = finite_or(s.pid_sp, 310.0).clamp(250.0, 500.0);
        let tj = finite_or(s.tj, 290.0).clamp(250.0, 500.0);
        let valve_pct = finite_or(s.valve_cmd_pct, 50.0).clamp(0.0, 100.0);

        // Conversión química global: X_A = 1 - C_A / C_A0
        let conversion = (1.0 - (ca / ca0_ref)).clamp(0.0, 1.0);

        // Nivel térmico normalizado: θ ∈ [0, 1] (escala visual 290 K – 390 K)
        let theta = ((t_real - 290.0) / 100.0).clamp(0.0, 1.0);
        let theta_j = ((tj - 280.0) / 80.0).clamp(0.0, 1.0);

        // Perfiles axiales para PFR (20 celdas) e integración espacial de velocidad de reacción
        let (axial_conv, axial_theta, hot_spot, hot_spot_temp_k, pfr_mean_r, pfr_mean_t) =
            if reactor == ReactorType::Pfr {
                let mut convs = Vec::with_capacity(20);
                let mut thetas = Vec::with_capacity(20);
                let mut cas_clean = Vec::with_capacity(20);
                let mut ts_clean = Vec::with_capacity(20);
                let mut max_t = t0_ref;
                let mut max_idx = 0;

                if let Some(cas) = &s.axial_ca {
                    for &c in cas.iter().take(20) {
                        let c_clean = finite_or(c, ca).max(0.0);
                        cas_clean.push(c_clean);
                        convs.push((1.0 - (c_clean / ca0_ref)).clamp(0.0, 1.0));
                    }
                }
                while convs.len() < 20 {
                    let prog = convs.len() as f64 / 19.0;
                    let c_est = (ca0_ref * (1.0 - prog * conversion)).max(0.0);
                    cas_clean.push(c_est);
                    convs.push((prog * conversion).clamp(0.0, 1.0));
                }

                if let Some(ts) = &s.axial_t {
                    for (i, &t) in ts.iter().take(20).enumerate() {
                        let t_clean = finite_or(t, t_real).clamp(250.0, 550.0);
                        ts_clean.push(t_clean);
                        thetas.push(((t_clean - 290.0) / 100.0).clamp(0.0, 1.0));
                        if t_clean > max_t {
                            max_t = t_clean;
                            max_idx = i;
                        }
                    }
                }
                while thetas.len() < 20 {
                    ts_clean.push(t_real);
                    thetas.push(theta);
                }

                // Integración promedio en las 20 celdas del PFR: r_i = k(T_i) * C_A,i * C_B,i
                let mut sum_r = 0.0;
                let mut sum_t = 0.0;
                for i in 0..20 {
                    let ca_i = cas_clean[i];
                    let consumed = (ca0_ref - ca_i).max(0.0);
                    let cb_i = (cb0_ref - consumed).max(0.0);
                    let r_i =
                        finite_or(params.reaction_rate(ca_i, cb_i, ts_clean[i]), 0.0).max(0.0);
                    sum_r += r_i;
                    sum_t += ts_clean[i];
                }

                let hot = if max_t - t0_ref > 8.0 {
                    Some(max_idx)
                } else {
                    None
                };

                (convs, thetas, hot, max_t, sum_r / 20.0, sum_t / 20.0)
            } else {
                (Vec::new(), Vec::new(), None, t_real, 0.0, t_real)
            };

        // En PFR el pico térmico axial puede superar la temperatura de salida
        let t_effective = if reactor == ReactorType::Pfr {
            t_real.max(hot_spot_temp_k)
        } else {
            t_real
        };

        // Velocidad intrínseca de reacción r (mol / (m³·s)) y actividad normalizada
        let reaction_rate = if reactor == ReactorType::Pfr {
            pfr_mean_r
        } else {
            finite_or(params.reaction_rate(ca, cb, t_real), 0.0).max(0.0)
        };
        let rate_norm = (0.5 * (1.0 + reaction_rate).log10()).clamp(0.0, 1.0);

        // Balance térmico instantáneo: calor generado Qg vs calor removido Qr (W y kW)
        let delta_h_abs = params.entalpia_reaccion.abs();
        let q_gen_w = finite_or(delta_h_abs * reaction_rate * params.volumen_reactor, 0.0).max(0.0);
        let t_for_jacket = if reactor == ReactorType::Pfr {
            pfr_mean_t
        } else {
            t_real
        };
        let q_rem_w = finite_or(
            params.coef_transferencia_ua * (t_for_jacket - tj).max(0.0)
                + f_in
                    * params.densidad_proceso
                    * params.capacidad_calorifica_proceso
                    * (t_real - t0_ref).max(0.0),
            1.0,
        )
        .max(1.0);
        let phi = q_gen_w / q_rem_w;

        // Indicador continuo de riesgo de embalamiento térmico (runaway)
        let risk_temp = smoothstep(t_sp + 5.0, t_sp + 30.0, t_effective);
        let risk_phi = smoothstep(1.05, 2.2, phi);
        let runaway_risk = (0.6 * risk_temp + 0.4 * risk_phi).clamp(0.0, 1.0);

        // Ebullición incipiente (solución acuosa cerca de 100 °C = 373.15 K)
        let boiling = smoothstep(363.0, 373.15, t_effective);

        // Caudales normalizados
        let coolant_flow = (valve_pct / 100.0).clamp(0.0, 1.0);
        let feed_flow = if reactor == ReactorType::Batch {
            if s.batch_phase == Some(BatchPhaseDto::Charging) {
                1.0
            } else {
                0.0
            }
        } else {
            (f_in / 0.01).clamp(0.0, 3.0)
        };

        let residence_s = if f_in > 1e-6 {
            finite_or(params.volumen_reactor / f_in, 0.0)
        } else {
            0.0
        };

        // Nivel de llenado y velocidad de agitación según reactor y fase de batch
        let (fill_target, agitator) = match reactor {
            ReactorType::Cstr => (0.82, if time_scale > 0.0 { 1.0 } else { 0.0 }),
            ReactorType::Pfr => (1.0, 0.0),
            ReactorType::Batch => match s.batch_phase {
                Some(BatchPhaseDto::Idle) | None => (0.0, 0.0),
                Some(BatchPhaseDto::Charging) => (0.85, if time_scale > 0.0 { 0.4 } else { 0.0 }),
                Some(BatchPhaseDto::Reacting) => (0.85, if time_scale > 0.0 { 1.0 } else { 0.0 }),
                Some(BatchPhaseDto::Draining) => (0.0, 0.0),
            },
        };

        Self {
            reactor,
            epoch: s.epoch,
            snap_immediate: false,
            time_scale,
            conversion,
            ca_mol_m3: ca,
            cb_mol_m3: cb,
            ca0_mol_m3: ca0_ref,
            t0_k: t0_ref,
            t_real_k: t_real,
            t_meas_k: t_meas,
            t_sp_k: t_sp,
            tj_k: tj,
            valve_pct,
            f_m3_s: f_in,
            theta,
            theta_j,
            reaction_rate,
            rate_norm,
            q_gen_kw: q_gen_w / 1000.0,
            q_rem_kw: q_rem_w / 1000.0,
            runaway_risk,
            boiling,
            coolant_flow,
            feed_flow,
            residence_s,
            fill_target,
            agitator,
            phase: s.batch_phase,
            stiffness: s.stiffness_warning,
            axial_conv,
            axial_theta,
            hot_spot,
            hot_spot_temp_k,
        }
    }

    /// Genera un cuadro de demostración estacionario para la vista de Galería.
    #[must_use]
    pub fn demo(reactor: ReactorType) -> Self {
        let (conv, fill, agit, phase, f_in, tau) = match reactor {
            ReactorType::Cstr => (0.65, 0.82, 1.0, None, 0.01, 100.0),
            ReactorType::Batch => (0.45, 0.85, 1.0, Some(BatchPhaseDto::Reacting), 0.0, 0.0),
            ReactorType::Pfr => (0.80, 1.0, 0.0, None, 0.01, 100.0),
        };

        let mut axial_conv = Vec::with_capacity(20);
        let mut axial_theta = Vec::with_capacity(20);
        if reactor == ReactorType::Pfr {
            for i in 0..20 {
                let frac = i as f64 / 19.0;
                axial_conv.push((1.0 - (-2.2 * frac).exp()).clamp(0.0, 1.0));
                let t_val = 300.0 + 35.0 * (-((frac - 0.35) * 4.0).powi(2)).exp();
                axial_theta.push(((t_val - 290.0) / 100.0).clamp(0.0, 1.0));
            }
        }

        Self {
            reactor,
            epoch: 0,
            snap_immediate: true,
            time_scale: 1.0,
            conversion: conv,
            ca_mol_m3: 2000.0 * (1.0 - conv),
            cb_mol_m3: 2000.0 * (1.0 - conv),
            ca0_mol_m3: 2000.0,
            t0_k: 300.0,
            t_real_k: 325.0,
            t_meas_k: 324.5,
            t_sp_k: 325.0,
            tj_k: 295.0,
            valve_pct: 45.0,
            f_m3_s: f_in,
            theta: 0.35,
            theta_j: 0.18,
            reaction_rate: 6.5,
            rate_norm: 0.40,
            q_gen_kw: 29.2,
            q_rem_kw: 28.5,
            runaway_risk: 0.0,
            boiling: 0.0,
            coolant_flow: 0.45,
            feed_flow: if reactor == ReactorType::Batch {
                0.0
            } else {
                1.0
            },
            residence_s: tau,
            fill_target: fill,
            agitator: agit,
            phase,
            stiffness: false,
            axial_conv,
            axial_theta,
            hot_spot: if reactor == ReactorType::Pfr {
                Some(7)
            } else {
                None
            },
            hot_spot_temp_k: if reactor == ReactorType::Pfr {
                335.0
            } else {
                325.0
            },
        }
    }

    /// Activa o desactiva el salto visual instantáneo sin interpolación (`snap_immediate`).
    #[must_use]
    pub const fn with_snap_immediate(mut self, snap_immediate: bool) -> Self {
        self.snap_immediate = snap_immediate;
        self
    }

    /// Construye un `SceneFrame` desde telemetría en vivo activando `snap_immediate`
    /// automáticamente cuando cambia la época (`epoch`) tras un Rewind.
    #[must_use]
    pub fn from_live_with_prev_epoch(
        reactor: ReactorType,
        s: &TelemetrySample,
        snap: Option<&RoomSnapshot>,
        speed: SimSpeed,
        params: &ReactorParams,
        prev_epoch: Option<u64>,
    ) -> Self {
        let mut frame = Self::from_live(reactor, s, snap, speed, params);
        frame.snap_immediate = prev_epoch.is_some_and(|e| e != s.epoch);
        frame
    }

    /// Serializa el cuadro a un objeto JavaScript para pasar a Three.js sin utilizar `serde`.
    #[must_use]
    pub fn to_js(&self) -> JsValue {
        let obj = js_sys::Object::new();
        let reactor_str = match self.reactor {
            ReactorType::Cstr => "cstr",
            ReactorType::Batch => "batch",
            ReactorType::Pfr => "pfr",
        };

        let phase_str = match self.phase {
            Some(BatchPhaseDto::Idle) => "idle",
            Some(BatchPhaseDto::Charging) => "charging",
            Some(BatchPhaseDto::Reacting) => "reacting",
            Some(BatchPhaseDto::Draining) => "draining",
            None => "",
        };

        let set_f64 = |key: &str, val: f64| {
            let _ = js_sys::Reflect::set(&obj, &JsValue::from_str(key), &JsValue::from_f64(val));
        };
        let set_str = |key: &str, val: &str| {
            let _ = js_sys::Reflect::set(&obj, &JsValue::from_str(key), &JsValue::from_str(val));
        };
        let set_bool = |key: &str, val: bool| {
            let _ = js_sys::Reflect::set(&obj, &JsValue::from_str(key), &JsValue::from_bool(val));
        };

        set_str("reactor", reactor_str);
        set_f64("epoch", self.epoch as f64);
        set_bool("snapImmediate", self.snap_immediate);
        set_f64("timeScale", self.time_scale);
        set_f64("conversion", self.conversion);
        set_f64("tRealK", self.t_real_k);
        set_f64("tMeasK", self.t_meas_k);
        set_f64("tSpK", self.t_sp_k);
        set_f64("tjK", self.tj_k);
        set_f64("theta", self.theta);
        set_f64("thetaJ", self.theta_j);
        set_f64("rateNorm", self.rate_norm);
        set_f64("runawayRisk", self.runaway_risk);
        set_f64("boiling", self.boiling);
        set_f64("coolantFlow", self.coolant_flow);
        set_f64("feedFlow", self.feed_flow);
        set_f64("residenceS", self.residence_s);
        set_f64("fillTarget", self.fill_target);
        set_f64("agitator", self.agitator);
        set_str("phase", phase_str);
        set_bool("stiffness", self.stiffness);

        let arr_conv = js_sys::Float64Array::new_with_length(self.axial_conv.len() as u32);
        for (i, &v) in self.axial_conv.iter().enumerate() {
            arr_conv.set_index(i as u32, v);
        }
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("axialConv"), &arr_conv);

        let arr_theta = js_sys::Float64Array::new_with_length(self.axial_theta.len() as u32);
        for (i, &v) in self.axial_theta.iter().enumerate() {
            arr_theta.set_index(i as u32, v);
        }
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("axialTheta"), &arr_theta);

        let hot_val = self.hot_spot.map_or(-1.0, |idx| idx as f64);
        set_f64("hotSpot", hot_val);

        obj.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_base() -> TelemetrySample {
        TelemetrySample {
            seq_id: 1,
            epoch: 1,
            sim_time_s: 10.0,
            ca: 1000.0,
            cb: 1000.0,
            t_real: 320.0,
            t_measured: 319.8,
            tj: 295.0,
            valve_cmd_pct: 45.0,
            pid_sp: 320.0,
            stiffness_warning: false,
            batch_phase: None,
            axial_ca: None,
            axial_t: None,
        }
    }

    #[test]
    fn conversion_should_normalize_against_ca0() {
        let params = ReactorParams::reference();
        let mut s = sample_base();
        s.ca = 2000.0;
        let f = SceneFrame::from_live(ReactorType::Cstr, &s, None, SimSpeed::X1, &params);
        assert!((f.conversion - 0.0).abs() < 1e-4);

        s.ca = 0.0;
        let f = SceneFrame::from_live(ReactorType::Cstr, &s, None, SimSpeed::X1, &params);
        assert!((f.conversion - 1.0).abs() < 1e-4);

        s.ca = 1000.0;
        let f = SceneFrame::from_live(ReactorType::Cstr, &s, None, SimSpeed::X1, &params);
        assert!((f.conversion - 0.5).abs() < 1e-4);
    }

    #[test]
    fn paused_speed_should_freeze_agitator_and_timescale() {
        let params = ReactorParams::reference();
        let s = sample_base();
        let f = SceneFrame::from_live(ReactorType::Cstr, &s, None, SimSpeed::Paused, &params);
        assert_eq!(f.time_scale, 0.0);
        assert_eq!(f.agitator, 0.0);
    }

    #[test]
    fn batch_phases_should_control_fill_agitator_and_feed() {
        let params = ReactorParams::reference();
        let mut s = sample_base();

        s.batch_phase = Some(BatchPhaseDto::Idle);
        let f = SceneFrame::from_live(ReactorType::Batch, &s, None, SimSpeed::X1, &params);
        assert_eq!(f.fill_target, 0.0);
        assert_eq!(f.agitator, 0.0);
        assert_eq!(f.feed_flow, 0.0);

        s.batch_phase = Some(BatchPhaseDto::Charging);
        let f = SceneFrame::from_live(ReactorType::Batch, &s, None, SimSpeed::X1, &params);
        assert_eq!(f.fill_target, 0.85);
        assert!(f.agitator > 0.0);
        assert_eq!(f.feed_flow, 1.0);

        s.batch_phase = Some(BatchPhaseDto::Reacting);
        let f = SceneFrame::from_live(ReactorType::Batch, &s, None, SimSpeed::X1, &params);
        assert_eq!(f.fill_target, 0.85);
        assert_eq!(f.agitator, 1.0);
        assert_eq!(f.feed_flow, 0.0);

        s.batch_phase = Some(BatchPhaseDto::Draining);
        let f = SceneFrame::from_live(ReactorType::Batch, &s, None, SimSpeed::X1, &params);
        assert_eq!(f.fill_target, 0.0);
        assert_eq!(f.agitator, 0.0);
    }

    #[test]
    fn pfr_should_detect_hotspot_and_keep_twenty_cells() {
        let params = ReactorParams::reference();
        let mut s = sample_base();
        let mut ts = vec![300.0; 20];
        ts[8] = 345.0;
        s.axial_t = Some(ts);

        let f = SceneFrame::from_live(ReactorType::Pfr, &s, None, SimSpeed::X1, &params);
        assert_eq!(f.hot_spot, Some(8));
        assert!((f.hot_spot_temp_k - 345.0).abs() < 1e-4);
        assert_eq!(f.axial_theta.len(), 20);
        assert_eq!(f.agitator, 0.0);
    }

    #[test]
    fn high_temperature_should_trigger_boiling_and_runaway_risk() {
        let params = ReactorParams::reference();
        let mut s = sample_base();
        s.t_real = 375.0;
        let f = SceneFrame::from_live(ReactorType::Cstr, &s, None, SimSpeed::X1, &params);
        assert!(f.boiling > 0.9);
        assert!(f.runaway_risk > 0.5);
    }

    #[test]
    fn nan_inputs_should_be_sanitized_to_preserve_partial_eq() {
        let params = ReactorParams::reference();
        let mut s = sample_base();
        s.ca = f64::NAN;
        s.t_real = f64::NAN;
        let f1 = SceneFrame::from_live(ReactorType::Cstr, &s, None, SimSpeed::X1, &params);
        let f2 = f1.clone();
        assert_eq!(f1, f2);
    }

    #[test]
    fn epoch_change_triggers_snap_immediate_for_rewind() {
        let params = ReactorParams::reference();
        let mut s = sample_base();
        s.epoch = 2;

        let same_epoch = SceneFrame::from_live_with_prev_epoch(
            ReactorType::Cstr,
            &s,
            None,
            SimSpeed::X1,
            &params,
            Some(2),
        );
        assert!(!same_epoch.snap_immediate);
        assert_eq!(same_epoch.epoch, 2);

        let rewound = SceneFrame::from_live_with_prev_epoch(
            ReactorType::Cstr,
            &s,
            None,
            SimSpeed::X1,
            &params,
            Some(1),
        );
        assert!(rewound.snap_immediate);
        assert_eq!(rewound.epoch, 2);

        let manual = same_epoch.with_snap_immediate(true);
        assert!(manual.snap_immediate);
    }
}
