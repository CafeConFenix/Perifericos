# Periféricos

<p align="center">
  <a href="https://github.com/CafeConFenix/Perifericos/releases/latest"><img alt="Última versión" src="https://img.shields.io/github/v/release/CafeConFenix/Perifericos?label=última%20versión"></a>
  <img alt="Descargas" src="https://img.shields.io/github/downloads/CafeConFenix/Perifericos/total?label=descargas">
  <img alt="Estrellas" src="https://img.shields.io/github/stars/CafeConFenix/Perifericos?style=flat&label=estrellas">
  <img alt="Licencia MIT" src="https://img.shields.io/badge/licencia-MIT-blue">
</p>

Una sola app, en Rust, para controlar el ratón ROG Gladius III Wireless AimPoint, los cascos Logitech G733 y el teclado RK-M75. Ligera: un solo ejecutable, sin servicios, y en reposo no repinta la ventana (solo busca dispositivos cada 3 s). Vive en la bandeja del sistema.

## Cómo sacar una versión

Al subir cambios de código a `main` (`Cargo.toml`, `Cargo.lock` o `crates/`), el workflow `.github/workflows/build.yml` prueba el núcleo, compila y publica una release (`v0.1.1`, `v0.1.2`...) con `Perifericos.exe` adjunto. Los cambios solo documentales no generan versiones. También se puede lanzar manualmente desde Actions. Esa versión se ve en la barra lateral de la app.

## Estructura

- `crates/core`: protocolos, registro de dispositivos y configuración. Sin dependencias; 109 tests.
- `crates/app`: interfaz (egui, estilo oscuro con barra lateral y acento verde), bandeja, transporte HID (hidapi) y logo (`assets/icon.svg`).

## Estado

| Dispositivo | Hecho | Falta |
| --- | --- | --- |
| Gladius III Wireless | Detección, DPI por etapas (se aplica y se vuelve a leer para verificar), etapa activa, guardar, batería. DPI (verificado por lectura), sondeo (verificado: 1000 Hz con el formato rellenado), iluminación (modos: 0 fija, 1 respiración, 2 ciclo, 4 apagada; se verifica por lectura), lectura de botones | Reasignar botones |
| Logitech G733 (`046D:0AB5`) | Detección, batería por voltaje (función `0x1F20`) y sidetone (`0x8300`), **experimentales** | Luces: color fijo y respiración (verificados), apagado y ciclo, todos verificados (función `0x8070` fn 3). Ecualizador de 10 bandas (`0x8310`, ±12 dB; experimental: se escribe y se lee de vuelta para verificar) |
| RK-M75 (`258A:0150`) | Detección, lectura de su configuración de 128 bytes y cambio del modo de luz (apagada / respiración confirmados), con copia de seguridad y verificación | Resto de ajustes de luz (brillo, color, velocidad) y teclas |

Los datos del ratón se han decodificado a partir de un volcado real (los tests usan esos bytes). Sin verificar con el hardware: escribir ajustes, y todo lo de los cascos.

## Cómo descubrir lo que falta (sin Wireshark)

En la pestaña **Prueba de hardware** hay tres botones de solo lectura: *Volcar ratón*, *Volcar cascos* (incluye consultas en bruto a las luces `0x8070`) y *Volcar teclado*. Si repites un volcado después de cambiar UN ajuste en el programa oficial (Armoury Crate, G HUB, el programa de RK), la app añade al final los bytes que han cambiado, que es lo que identifica cada campo.

## Fuentes de los protocolos

libratbag (`src/asus.h`), rog-mouse-control-center, rogdrv-web (MIT, con avisos en su `THIRD_PARTY_NOTICES.md`).

## Pestaña "Prueba de hardware"

Lista las interfaces HID que ve Windows con VID:PID, página de uso e interfaz.

## Teclado RK-M75

El protocolo sale de una captura real del programa oficial (USBPcap): informes de 20 bytes con ID `0x13` por la interfaz FF02 (uso 2). La configuración son 128 bytes en 10 paquetes con suma de comprobación; ver `crates/core/src/rk.rs`. Para descubrir qué byte es cada ajuste: en *Prueba de hardware* pulsa *Volcar teclado*, cambia UN ajuste en el programa de RK y vuelve a volcar; la sección CAMBIOS muestra el byte.

## Actualizar sin descargar el exe

Abajo del menú lateral hay un botón **Buscar actualizaciones**. Al subir a GitHub una versión nueva
(el workflow crea la release solo), pulsa ese botón: si hay una versión más nueva cambia a
**Actualizar ahora**, descarga `Perifericos.exe`, lo sustituye y se reinicia. El repositorio debe ser
**público** (si es privado, GitHub no deja descargar sin credenciales). La primera vez que uses esta
función tienes que instalar a mano la versión que la incluye.

## Licencia y dependencias

El código original de este repositorio se distribuye bajo la [licencia MIT](LICENSE). Las bibliotecas de Rust y otros componentes de terceros conservan sus propias licencias y avisos; consulta sus metadatos y archivos de licencia upstream antes de redistribuir binarios o componentes por separado. Las referencias de protocolo indicadas arriba se reconocen en `THIRD_PARTY_NOTICES.md`.

## Navegación

**Inicio** muestra una tarjeta por periférico (dibujo, nombre y estado); al pulsarla se abre la página de ese
periférico. Las fotos reales de los productos se pueden añadir en la versión final.
