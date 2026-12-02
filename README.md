# Periféricos

Una sola app, en Rust, para controlar el ratón ROG Gladius III Wireless AimPoint, los cascos Logitech G733 y el teclado RK-M75. Ligera: un solo ejecutable, sin servicios, y en reposo no repinta la ventana (solo busca dispositivos cada 3 s). Vive en la bandeja del sistema.

## Cómo sacar una versión

Sube el contenido de esta carpeta a GitHub. El workflow `.github/workflows/build.yml` prueba el núcleo, compila y crea solo un release (`v0.1.1`, `v0.1.2`...) con `Perifericos.exe` adjunto. Esa versión se ve en la barra lateral de la app.

## Estructura

- `crates/core`: protocolos, registro de dispositivos y configuración. Sin dependencias; 30 tests.
- `crates/app`: interfaz (egui, estilo oscuro con barra lateral y acento verde), bandeja, transporte HID (hidapi) y logo (`assets/icon.svg`).

## Estado

| Dispositivo | Hecho | Falta |
| --- | --- | --- |
| Gladius III Wireless | Detección, DPI por etapas, etapa activa, guardar en el ratón, lectura de batería y etapa activa | Polling rate, iluminación y botones: sus comandos están documentados pero no el formato de los datos |
| Logitech G733 (`046D:0AB5`) | Detección | Batería, sidetone y luces: no hay documentación abierta; hay que capturar el tráfico de G HUB |
| RK-M75 (`258A:0150`) | Detección | Protocolo completo: capturar el tráfico del programa oficial con Wireshark + USBPcap |

Sin verificar con el hardware: guardar en el ratón, batería y lectura de la etapa activa. La bandeja y cerrar a bandeja tampoco se han probado.

## Fuentes de los protocolos

libratbag (`src/asus.h`), rog-mouse-control-center, rogdrv-web (MIT, con avisos en su `THIRD_PARTY_NOTICES.md`).

## Pestaña "Prueba de hardware"

Lista las interfaces HID que ve Windows con VID:PID, página de uso e interfaz.
