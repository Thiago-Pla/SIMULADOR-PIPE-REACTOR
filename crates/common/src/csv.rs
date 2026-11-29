use std::fmt::Write;

use crate::protocol::dto::{BatchPhaseDto, TelemetrySample};

pub const CSV_HEADER: &str = "seq_id,epoch,sim_time_s,ca,cb,t_real,t_measured,tj,valve_cmd_pct,pid_sp,stiffness_warning,batch_phase\n";

pub fn to_csv(samples: &[TelemetrySample]) -> String {
    // Preasignamos la capacidad total estimada calculando ~80 bytes por muestra formateada.
    // Esta reserva inicial evita múltiples realocaciones dinámicas (realloc) en el heap al exportar miles de muestras.
    let mut out = String::with_capacity(CSV_HEADER.len() + samples.len() * 80);

    out.push_str(CSV_HEADER);

    for s in samples {
        let phase = match s.batch_phase {
            Some(BatchPhaseDto::Idle) => "idle",
            Some(BatchPhaseDto::Charging) => "charging",
            Some(BatchPhaseDto::Reacting) => "reacting",
            Some(BatchPhaseDto::Draining) => "draining",
            None => "",
        };

        let _ = writeln!(
            // writeln interpola cada variable separándola por coma y añade un salto de línea \n al final de la fil
            out,
            "{},{},{},{},{},{},{},{},{},{},{},{}",
            s.seq_id,
            s.epoch,
            s.sim_time_s,
            s.ca,
            s.cb,
            s.t_real,
            s.t_measured,
            s.tj,
            s.valve_cmd_pct,
            s.pid_sp,
            s.stiffness_warning,
            phase
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::dto::BatchPhaseDto;

    fn sample_fixture(seq_id: u64, phase: Option<BatchPhaseDto>) -> TelemetrySample {
        TelemetrySample {
            seq_id,
            epoch: 1,
            sim_time_s: 0.5,
            ca: 100.25,
            cb: 80.5,
            t_real: 350.1,
            t_measured: 350.2,
            tj: 295.0,
            valve_cmd_pct: 45.0,
            pid_sp: 350.0,
            stiffness_warning: false,
            batch_phase: phase,
            axial_ca: None,
            axial_t: None,
        }
    }

    #[test]
    fn test_empty_samples_returns_header_only() {
        let csv = to_csv(&[]);
        assert_eq!(csv, CSV_HEADER);
    }

    #[test]
    fn test_format_samples_to_csv_rows() {
        let samples = vec![sample_fixture(1, Some(BatchPhaseDto::Reacting))];
        let csv = to_csv(&samples);
        let lines: Vec<&str> = csv.lines().collect();

        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], CSV_HEADER.trim_end());
        assert_eq!(
            lines[1],
            "1,1,0.5,100.25,80.5,350.1,350.2,295,45,350,false,reacting"
        );
    }

    #[test]
    fn test_optional_batch_phase_empty_when_none() {
        let samples = vec![sample_fixture(2, None)];
        let csv = to_csv(&samples);
        let lines: Vec<&str> = csv.lines().collect();

        assert_eq!(lines.len(), 2);
        assert_eq!(
            lines[1],
            "2,1,0.5,100.25,80.5,350.1,350.2,295,45,350,false,"
        );
    }
}
