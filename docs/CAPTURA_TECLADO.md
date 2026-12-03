# Cómo capturar el protocolo del teclado RK-M75

Objetivo: ver los bytes que el programa oficial de RK envía al teclado cuando cambias un ajuste.

## Qué instalar
1. **Programa oficial de RK** para el M75 (descárgalo de la web de Royal Kludge, sección de descargas/soporte).
2. **Wireshark** (wireshark.org). En el instalador deja marcada la opción **USBPcap** y reinicia el PC al terminar.

## Cómo capturar (una captura por cada cambio)
1. Cierra otros programas que usen USB (Armoury, G HUB...). Conecta el teclado por cable.
2. Abre Wireshark. Verás interfaces `USBPcap1`, `USBPcap2`... Elige la que tenga más actividad al pulsar teclas en el teclado (haz doble clic en ella).
3. Con la captura en marcha, abre el programa de RK y haz **un solo cambio**, por ejemplo subir el brillo, y pulsa su botón de aplicar/guardar.
4. Para la captura (cuadrado rojo) y guarda: Archivo > Guardar como, formato `.pcapng`. Ponle nombre que diga qué cambiaste: `brillo_5_a_2.pcapng`.
5. Repite lo mismo con otros cambios, uno por captura:
   - cambiar el modo de luz (por ejemplo, de uno a otro, anotando cuáles);
   - cambiar el color (anota el color exacto);
   - cambiar la velocidad;
   - opcional: reasignar una tecla.
6. Envíame los `.pcapng` (puedes comprimirlos en zip) y dime qué cambiaste en cada uno.

Truco: en el cuadro de filtro de Wireshark escribe `usb.bmRequestType == 0x21` para ver solo lo que el PC envía al teclado.
