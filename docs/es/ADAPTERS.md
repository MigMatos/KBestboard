# Efectos portables y adaptadores

## Límites

`crates/core` contiene geometría, efectos, composición, scripts, acciones y transiciones. No depende de Windows, USB ni un transporte concreto. `KeyboardLayout` describe IDs, leyendas, coordenadas, tamaños, teclas virtuales y referencias LED. `FrameSink` es la frontera del host; `PreviewSink` funciona sin salida física.

Valida antes de renderizar: 1–256 IDs únicos, dimensiones finitas positivas, rectángulos contenidos y referencias LED únicas acotadas. El fotograma tiene una tripleta RGB por elemento de `layout.keys`, en su orden. Las máscaras usan **IDs**, no índices ni códigos virtuales. No deduzcas el cableado LED de otro dispositivo sólo por la posición visual.

Las superposiciones española, inglesa y rusa comparten geometría/cableado B94 comprobados y sólo cambian leyendas. No verifican otras ediciones físicas. Auto comprueba el descriptor USB completo para salida y el idioma de entrada de Windows para leyendas; USB no identifica de forma fiable lo impreso en las teclas.

## Layout de vista previa

Coloca un JSON en `data/layouts/`, reinicia el motor y elígelo en Ajustes. `assets/layout.json` ejemplifica el esquema. Hay límites de tamaño/cantidad y validación; no se reemplazan IDs incluidos. Los archivos personalizados son **siempre sólo vista previa**, aunque indiquen `verified:true`. El reloj/pixel art fijo de 17×6 está acotado ante geometrías sin esos píxeles.

## Añadir salida

1. Identifica VID, PID, revisión, colección, usage page, usage y longitudes de reportes mediante lectura.
2. Separa codificación de paquetes, geometría y efectos. Implementa `FrameSink` en un host; no HID bruto en efectos/plugins.
3. Añade pruebas deterministas del codificador, validación, propietario exclusivo, límites/timeouts y parada ante error.
4. Documenta cómo habilitar streaming y qué persiste. No infieras protocolo de nombres parecidos.
5. Mantén el adaptador en investigación hasta tener evidencia de reportes y mapa LED. La verificación física es independiente.

`assets/adapters/k500-b94.json` describe la única entrada compilada permitida. `assets/device-research.json` registra candidatos sin habilitarlos. Bluetooth y 2,4 GHz son transportes separados, no alias de USB.

## Emisores fijos

`ColorCapability::FixedPerKey` y `project_colors` proyectan la intensidad del efecto sobre un mapa físico. Una animación roja no vuelve rojo un LED verde fijo; negro permanece apagado. Requiere mapa medido y control de intensidad por tecla comprobado. El nombre Mixed Light no demuestra ninguno. No se incluye mapa arcoíris ni codificador de paquetes adivinados.

Efectos/plugins deben consultar capacidades, usar geometría normalizada y localizar teclas por semántica/código virtual cuando proceda, sin asumir 95 elementos ni numérico concreto. `tests/portability.rs` prueba fixtures de 61, 87, 94, 104, 108 y 128 teclas sin tocar hardware.
