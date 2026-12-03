//! Utilidades de diagnóstico: comparar volcados para ver qué byte cambia al
//! tocar un ajuste en el programa oficial.

/// Diferencias entre dos volcados: (posición, valor anterior, valor nuevo).
/// Si las longitudes difieren, solo se compara hasta la más corta.
pub fn bytes_diff(before: &[u8], after: &[u8]) -> Vec<(usize, u8, u8)> {
    before
        .iter()
        .zip(after)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, (a, b))| (i, *a, *b))
        .collect()
}
