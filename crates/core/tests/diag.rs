use periferico_core::diag::bytes_diff;

#[test]
fn sin_cambios_no_devuelve_nada() {
    assert!(bytes_diff(&[1, 2, 3], &[1, 2, 3]).is_empty());
}

#[test]
fn indica_posicion_valor_anterior_y_nuevo() {
    assert_eq!(bytes_diff(&[1, 2, 3, 4], &[1, 9, 3, 7]), vec![(1, 2, 9), (3, 4, 7)]);
}

#[test]
fn si_las_longitudes_difieren_compara_hasta_la_mas_corta() {
    assert_eq!(bytes_diff(&[1, 2], &[1, 2, 3, 4]), vec![]);
    assert_eq!(bytes_diff(&[5, 2, 9], &[1, 2]), vec![(0, 5, 1)]);
}
