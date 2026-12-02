# Periféricos

Una sola app, en Rust, para controlar el ratón ROG Gladius III Wireless AimPoint, los cascos Logitech G733 y el teclado RK-M75. Ligera: un solo ejecutable, sin servicios, y en reposo no repinta la ventana (solo busca dispositivos cada 3 s).

## Estructura

- `crates/core`: protocolos, registro de dispositivos y configuración. Sin dependencias; 20 tests.
- `crates/app`: interfaz (egui, estilo oscuro con barra lateral y acento verde) y transporte HID (hidapi).

## Estado

| Dispositivo | Hecho | Falta |
| --- | --- | --- |
| Gladius III Wireless | Detección, DPI por etapas, etapa activa | Verificarlo con el ratón real; polling rate, iluminación, batería, botones |
| Logitech G733 | Detección (IDs sin confirmar) | Batería, sidetone, luces |
| RK-M75 | Nada | IDs USB y protocolo: capturar con Wireshark + USBPcap |

## Compilar

El workflow `.github/workflows/build.yml` compila en Windows y publica `periferico.exe` como artefacto. En local: `cargo build --release -p periferico`.

La app todavía no se ha compilado nunca: las versiones de `eframe` y `hidapi` están sin comprobar y es probable que la primera compilación pida retoques.

## Pestaña "Prueba de hardware"

Lista las interfaces HID que ve Windows con VID:PID, página de uso e interfaz. Sirve para confirmar los IDs reales de tus dispositivos y para completar el RK-M75.

## Siguiente

1. Primera compilación y arreglos.
2. Verificar la trama del ratón con el dispositivo real.
3. Icono de bandeja para vivir en segundo plano.
4. G733 (portar de HeadsetControl), iluminación y resto de funciones del ratón.
5. RK-M75 por ingeniería inversa.
