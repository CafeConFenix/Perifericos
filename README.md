# Periféricos

Una sola app, en Rust, para controlar el ratón ROG Gladius III Wireless AimPoint, los cascos Logitech G733 y el teclado RK-M75. Ligera: un solo ejecutable, sin servicios, y en reposo no repinta la ventana (solo busca dispositivos cada 3 s). Vive en la bandeja del sistema.

## Cómo sacar una versión

Sube el contenido de esta carpeta a GitHub. El workflow `.github/workflows/build.yml` prueba el núcleo, compila y crea solo un release (`v0.1.1`, `v0.1.2`...) con `Perifericos.exe` adjunto. Esa versión se ve en la barra lateral de la app.

## Estructura

- `crates/core`: protocolos, registro de dispositivos y configuración. Sin dependencias; 48 tests.
- `crates/app`: interfaz (egui, estilo oscuro con barra lateral y acento verde), bandeja, transporte HID (hidapi) y logo (`assets/icon.svg`).

## Estado

| Dispositivo | Hecho | Falta |
| --- | --- | --- |
| Gladius III Wireless | Detección, DPI por etapas, etapa activa, guardar en el ratón, batería | Polling rate, iluminación y botones: se conocen los comandos de lectura, falta el formato de los datos |
| Logitech G733 (`046D:0AB5`) | Detección, batería por voltaje y sidetone (HID++ 2.0, **experimental**) | Luces: sin documentación pública |
| RK-M75 (`258A:0150`) | Detección | Protocolo completo: sin documentación pública |

Sin verificar con el hardware: guardar en el ratón, batería del ratón, y todo lo de los cascos. La bandeja tampoco se ha probado.

## Cómo descubrir lo que falta (sin Wireshark)

En la pestaña **Prueba de hardware** hay tres botones de solo lectura: *Volcar ratón*, *Volcar cascos* y *Volcar teclado*. Muestran lo que responde cada dispositivo (y, en el teclado, qué informes acepta). Se copian con *Copiar volcado* y se usan para descifrar el formato de cada función.

## Fuentes de los protocolos

libratbag (`src/asus.h`), rog-mouse-control-center, rogdrv-web (MIT, con avisos en su `THIRD_PARTY_NOTICES.md`).

## Pestaña "Prueba de hardware"

Lista las interfaces HID que ve Windows con VID:PID, página de uso e interfaz.
