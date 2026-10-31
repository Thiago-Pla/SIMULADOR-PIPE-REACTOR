//! Buffer de telemetría circular

use std::collections::VecDeque;

use crate::types::BatchPhase;

// Muestra puntual de telemetría registrada por el buffer.
#[derive(Debug, Clone, PartialEq)]
pub struct TelemetrySample {
    pub seq_id: u64,
    pub epoch: u64,
    pub t_sim: f64,
    pub temp_real: f64,
    pub temp_medida: f64,
    pub ca: f64,
    pub cb: f64,
    pub tj: f64,
    pub salida_pid: f64,
    pub consigna: f64,
    pub rigidez: bool,
    pub fase_lote: Option<BatchPhase>,
}

// Datos sin secuencia requeridos para registrar una muestra.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TelemetryData {
    pub t_sim: f64,
    pub temp_real: f64,
    pub temp_medida: f64,
    pub ca: f64,
    pub cb: f64,
    pub tj: f64,
    pub salida_pid: f64,
    pub consigna: f64,
    pub rigidez: bool,
    pub fase_lote: Option<BatchPhase>,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum DeltaQueryError {
    Desfase,
    EpocaInvalida,
}

// Registro en memoria de telemetría con soporte de secuencias, épocas y rebobinado.
#[derive(Debug, Clone)]
pub struct TelemetryLog {
    capacity: usize,
    current_epoch: u64,
    next_seq_id: u64,
    buffer: VecDeque<TelemetrySample>,
}

impl TelemetryLog {
    // Crea un nuevo buffer de telemetría con una capacidad máxima de muestras.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1); // con max(1) se evita que se llame con new(0)
        Self {
            capacity: cap,
            current_epoch: 1,
            next_seq_id: 1,
            buffer: VecDeque::with_capacity(cap),
        }
    }

    // Registra una nueva muestra en el buffer, asignándole `seq_id` monótono y la época actual.
    //
    // Si el buffer alcanza su capacidad máxima, descarta la muestra más antigua de forma circular.
    pub fn push(&mut self, data: TelemetryData) -> TelemetrySample {
        let sample = TelemetrySample {
            seq_id: self.next_seq_id,
            epoch: self.current_epoch,
            t_sim: data.t_sim,
            temp_real: data.temp_real,
            temp_medida: data.temp_medida,
            ca: data.ca,
            cb: data.cb,
            tj: data.tj,
            salida_pid: data.salida_pid,
            consigna: data.consigna,
            rigidez: data.rigidez,
            fase_lote: data.fase_lote,
        };

        self.next_seq_id = self.next_seq_id.saturating_add(1); // suma 1 al naterior seq_id y evita overflow con saturating_add(1)

        if self.buffer.len() >= self.capacity {
            self.buffer.pop_front();
        }

        self.buffer.push_back(sample.clone());
        sample
    }

    // Retorna las muestras generadas después de `last_seq_id` dentro de la época `client_epoch`.
    pub fn get_since(
        &self,
        last_seq_id: u64,
        client_epoch: u64,
    ) -> Result<Vec<TelemetrySample>, DeltaQueryError> {
        if client_epoch != self.current_epoch {
            return Err(DeltaQueryError::EpocaInvalida);
        }

        if self.buffer.is_empty() {
            return Ok(Vec::new());
        }

        let oldest_seq = self.buffer.front().map(|s| s.seq_id).unwrap_or(1);
        let latest_seq = self.buffer.back().map(|s| s.seq_id).unwrap_or(0);

        // Si el cliente pide seq_id 0 pero la muestra 1 ya fue purgada, hay desfase.
        if oldest_seq > last_seq_id.saturating_add(1) {
            return Err(DeltaQueryError::Desfase);
        }

        // Si el cliente ya tiene la última muestra, delta vacío
        if last_seq_id >= latest_seq {
            return Ok(Vec::new());
        }

        // Como el buffer está ordenado por seq_id (estrictamente creciente), usamos búsqueda binaria para ubicar el punto de corte en lugar de filtrar todo.
        let split_idx = self.buffer.partition_point(|s| s.seq_id <= last_seq_id);

        let delta = self.buffer.range(split_idx..).cloned().collect();

        Ok(delta)
    }

    // se llama cuando el simulador restaura un instante anterior, y deja el log consistente con esa nueva línea de tiempo.
    pub fn rewind_to(&mut self, t_restored: f64) {
        // Incrementa la época para invalidar consultas delta de la línea de tiempo anterior
        self.current_epoch = self.current_epoch.saturating_add(1);

        // Búsqueda binaria O(log N) del índice de corte y truncado directo
        let keep_count = self.buffer.partition_point(|s| s.t_sim <= t_restored);
        self.buffer.truncate(keep_count);
    }

    #[must_use]
    pub fn latest(&self) -> Option<&TelemetrySample> {
        self.buffer.back()
    }

    /// Retorna el `seq_id` más antiguo disponible en el buffer.
    #[must_use]
    pub fn oldest_seq_id(&self) -> Option<u64> {
        self.buffer.front().map(|s| s.seq_id)
    }

    #[must_use]
    pub fn current_epoch(&self) -> u64 {
        self.current_epoch
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Retorna una copia de todas las muestras actualmente contenidas en el buffer,
    /// ordenadas cronológicamente de la más antigua a la más nueva.
    #[must_use]
    pub fn all_samples(&self) -> Vec<TelemetrySample> {
        self.buffer.iter().cloned().collect()
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn sample_data(t_sim: f64) -> TelemetryData {
        TelemetryData {
            t_sim,
            temp_real: 350.0 + t_sim * 0.1,
            temp_medida: 350.2 + t_sim * 0.1,
            ca: 500.0 - t_sim * 0.5,
            cb: 450.0 - t_sim * 0.5,
            tj: 295.0,
            salida_pid: 45.0,
            consigna: 350.0,
            rigidez: false,
            fase_lote: None,
        }
    }

    #[test]
    fn test_record_monotonic_seq_id() {
        let mut log = TelemetryLog::new(10);
        assert!(log.is_empty());
        assert_eq!(log.len(), 0);

        let s1 = log.push(sample_data(0.0));
        assert_eq!(s1.seq_id, 1);
        assert_eq!(s1.epoch, 1);
        assert_eq!(s1.t_sim, 0.0);
        assert_eq!(log.len(), 1);

        let s2 = log.push(sample_data(0.1));
        assert_eq!(s2.seq_id, 2);
        assert_eq!(s2.epoch, 1);
        assert_eq!(s2.t_sim, 0.1);

        let s3 = log.push(sample_data(0.2));
        assert_eq!(s3.seq_id, 3);
        assert_eq!(log.len(), 3);

        assert_eq!(log.latest().unwrap().seq_id, 3);
        assert_eq!(log.oldest_seq_id(), Some(1));
    }

    #[test]
    fn test_capacity_eviction_circular() {
        let mut log = TelemetryLog::new(3);

        log.push(sample_data(0.0)); // seq 1
        log.push(sample_data(0.1)); // seq 2
        log.push(sample_data(0.2)); // seq 3
        assert_eq!(log.len(), 3);
        assert_eq!(log.oldest_seq_id(), Some(1));

        // Agregar la 4ta debe purgar la 1ra
        let s4 = log.push(sample_data(0.3)); // seq 4
        assert_eq!(s4.seq_id, 4);
        assert_eq!(log.len(), 3);
        assert_eq!(log.oldest_seq_id(), Some(2));

        // Agregar la 5ta debe purgar la 2da
        log.push(sample_data(0.4)); // seq 5
        assert_eq!(log.len(), 3);
        assert_eq!(log.oldest_seq_id(), Some(3));
    }

    #[test]
    fn test_get_since_normal_delta() {
        let mut log = TelemetryLog::new(10);
        for i in 1..=5 {
            log.push(sample_data(i as f64 * 0.1));
        }

        // Cliente tiene seq_id = 2, época = 1 -> pide desde seq_id = 2
        let delta = log.get_since(2, 1).expect("Debe retornar muestras delta");
        assert_eq!(delta.len(), 3);
        assert_eq!(delta[0].seq_id, 3);
        assert_eq!(delta[1].seq_id, 4);
        assert_eq!(delta[2].seq_id, 5);
    }

    #[test]
    fn test_get_since_up_to_date() {
        let mut log = TelemetryLog::new(10);
        log.push(sample_data(0.1));
        log.push(sample_data(0.2));

        // Cliente ya tiene la última muestra (seq_id = 2)
        let delta = log.get_since(2, 1).expect("Consulta válida");
        assert!(delta.is_empty(), "Si está al día, el delta debe ser vacío");
    }

    #[test]
    fn test_get_since_fresh_client_start() {
        let mut log = TelemetryLog::new(10);
        for i in 1..=3 {
            log.push(sample_data(i as f64 * 0.1));
        }

        // Cliente recién conectado solicita desde seq_id = 0
        let delta = log.get_since(0, 1).expect("Cliente desde 0");
        assert_eq!(delta.len(), 3);
        assert_eq!(delta[0].seq_id, 1);
        assert_eq!(delta[2].seq_id, 3);
    }

    #[test]
    fn test_get_since_gap_detected_when_sample_purged() {
        let mut log = TelemetryLog::new(3);
        for i in 1..=5 {
            log.push(sample_data(i as f64 * 0.1));
        }
        // El buffer ahora solo contiene seq_id 3, 4, 5. Las muestras 1 y 2 fueron purgadas.
        assert_eq!(log.oldest_seq_id(), Some(3));

        // Cliente lento pide desde seq_id = 1 (que ya no existe)
        let result = log.get_since(1, 1);
        assert_eq!(
            result,
            Err(DeltaQueryError::Desfase),
            "Debe detectar desfase cuando el seq_id pedido fue descartado por capacidad"
        );
    }

    #[test]
    fn test_get_since_epoch_mismatch_detected() {
        let mut log = TelemetryLog::new(10);
        log.push(sample_data(1.0)); // epoca 1

        // Rebobinamos, lo cual incrementa la época a 2
        log.rewind_to(0.5);

        // Cliente solicita con la época vieja (1)
        let result = log.get_since(1, 1);
        assert_eq!(
            result,
            Err(DeltaQueryError::EpocaInvalida),
            "Debe detectar época inválida si el cliente no está en la época activa"
        );
    }

    #[test]
    fn test_rewind_truncates_history_and_bumps_epoch() {
        let mut log = TelemetryLog::new(20);

        // Grabamos 5 muestras de t = 0.0 a t = 4.0
        for i in 0..5 {
            log.push(sample_data(i as f64));
        }
        assert_eq!(log.len(), 5);
        assert_eq!(log.current_epoch(), 1);

        log.rewind_to(2.0);

        assert_eq!(
            log.current_epoch(),
            2,
            "La época debe incrementarse tras rebobinado"
        );
        assert_eq!(log.len(), 3);
        assert_eq!(log.latest().unwrap().t_sim, 2.0);

        // Al reanudar la simulación tras el rebobinado, las nuevas muestras
        // se graban con la nueva época (2) y continúan la secuencia monótona sin colisionar
        let s_new = log.push(sample_data(2.5));
        assert_eq!(s_new.epoch, 2);
        assert_eq!(s_new.t_sim, 2.5);
        assert!(
            s_new.seq_id > 5,
            "seq_id debe ser monótono y no repetir números"
        );

        // Consulta delta con la nueva época
        let delta = log.get_since(0, 2).expect("Consulta válida en nueva época");
        assert_eq!(delta.len(), log.len());
        assert_eq!(delta.last().unwrap().seq_id, s_new.seq_id);
    }

    #[test]
    fn test_rewind_to_zero_clears_all() {
        let mut log = TelemetryLog::new(10);
        log.push(sample_data(1.0));
        log.push(sample_data(2.0));

        // Rebobinado a un tiempo anterior a todas las muestras
        log.rewind_to(0.0);

        assert_eq!(log.len(), 0);
        assert!(log.is_empty());
        assert_eq!(log.current_epoch(), 2);
    }

    #[test]
    fn test_rewind_to_future_leaves_history_intact() {
        let mut log = TelemetryLog::new(10);
        log.push(sample_data(1.0));
        log.push(sample_data(2.0));

        // Rebobinado a un tiempo futuro no trunca nada
        log.rewind_to(5.0);

        assert_eq!(log.len(), 2);
        assert_eq!(log.current_epoch(), 2);
    }

    #[test]
    fn test_stress_continuous_eviction() {
        // Simula horas de operación donde el buffer rota constantemente.
        // Capacidad de 10,000 pero insertamos 1,000,000 de muestras.
        let capacity = 10_000;
        let total_inserts = 1_000_000;
        let mut log = TelemetryLog::new(capacity);

        for i in 1..=total_inserts {
            log.push(sample_data(i as f64));
        }

        assert_eq!(log.len(), capacity);
        // La última muestra debe tener el ID del millón
        assert_eq!(log.latest().unwrap().seq_id, total_inserts as u64);
        // La más antigua debe ser (1,000,000 - 10,000 + 1)
        assert_eq!(
            log.oldest_seq_id(),
            Some((total_inserts - capacity + 1) as u64)
        );
    }

    #[test]
    fn test_stress_large_delta_query() {
        // Valida la optimización de la búsqueda binaria (partition_point).
        // Si usáramos iter().filter(), este test sería notablemente más lento.
        let capacity = 500_000;
        let mut log = TelemetryLog::new(capacity);

        // Llenamos el buffer al máximo
        for i in 1..=capacity {
            log.push(sample_data(i as f64));
        }

        // Un cliente pide las últimas 200,000 muestras
        let request_from_seq = 300_000;
        let delta = log.get_since(request_from_seq, 1).expect("Sin desfase");

        assert_eq!(delta.len(), 200_000);
        assert_eq!(delta.first().unwrap().seq_id, 300_001);
        assert_eq!(delta.last().unwrap().seq_id, 500_000);
    }

    #[test]
    fn test_stress_massive_rewind() {
        // Verifica que el recolector de basura (pop_back iterativo)
        // no colapse ni se desborde al eliminar cientos de miles de elementos.
        let capacity = 200_000;
        let mut log = TelemetryLog::new(capacity);

        for i in 1..=capacity {
            log.push(sample_data(i as f64));
        }

        // Rebobinamos exactamente a la mitad (t = 100,000.0)
        log.rewind_to(100_000.0);

        assert_eq!(log.len(), 100_000);
        assert_eq!(log.latest().unwrap().t_sim, 100_000.0);
        assert_eq!(log.current_epoch(), 2);
    }

    #[test]
    fn test_telemetry_batch_phase_and_stiffness() {
        let mut log = TelemetryLog::new(5);
        let mut data = sample_data(1.0);
        data.cb = 320.0;
        data.tj = 290.0;
        data.rigidez = true;
        data.fase_lote = Some(BatchPhase::Reacting);

        let s = log.push(data);
        assert_eq!(s.cb, 320.0);
        assert_eq!(s.tj, 290.0);
        assert!(s.rigidez);
        assert_eq!(s.fase_lote, Some(BatchPhase::Reacting));

        let delta = log.get_since(0, 1).expect("Consulta delta");
        assert_eq!(delta.len(), 1);
        assert_eq!(delta[0].fase_lote, Some(BatchPhase::Reacting));
        assert!(delta[0].rigidez);
    }

    #[test]
    fn test_all_samples_returns_complete_ordered_history() {
        let mut log = TelemetryLog::new(3);
        log.push(sample_data(0.0));
        log.push(sample_data(0.1));
        log.push(sample_data(0.2));

        let samples = log.all_samples();
        assert_eq!(samples.len(), 3);
        assert_eq!(samples[0].seq_id, 1);
        assert_eq!(samples[1].seq_id, 2);
        assert_eq!(samples[2].seq_id, 3);
    }
}
