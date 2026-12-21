# KBestboard 1.2.1 — recuperación de iluminación y arranque portable

- Muestra la pausa global en el estado en vivo del editor, independientemente de la conexión USB.
- Identifica el editor del motor activo cuando otra carpeta portable recibe un error de API; permite abrirlo sin cambiar permisos.
- Recupera desconexiones USB transitorias, incluido `0x800701B1`, con reintentos limitados, revalidación del descriptor y frames nuevos. La desconexión manual, un cambio de identidad u otro controlador detienen la recuperación.
- Mantiene una operación USB en curso, limita la cancelación, impide emisores simultáneos y adapta el ritmo USB independientemente de la captura y el renderizado.
- Aísla la captura nativa de audio/vídeo en un proceso hijo supervisado con respaldo y recuperación limitada. Añade un límite físico global opcional que incluye los subperfiles externos.
- Añade `--diagnose-devices --no-lighting` para identificar descriptores mediante sólo lectura y opciones portables de relleno de bordes/transitorios rápidos. Las configuraciones existentes mantienen las nuevas opciones de captura desactivadas.
- Amplía los fixtures para fallos de dispositivos, identidad de procesos, carpetas distintas, distribuciones variables y cierres/bloqueos de captura. Conserva cinco catálogos sin conexión y manuales emparejados alineados.

## Compatibilidad y actualización

El núcleo de efectos admite distribuciones validadas y hosts `FrameSink` independientes. Los fixtures cubren 61, 87, 94, 104, 108 y 128 teclas. La detección USB no depende de una instancia personal del dispositivo, número de serie, cuenta ni ruta de instalación.

La salida física sigue limitada al adaptador compilado K500-B94 RGB cableado: VID `258A`, PID `0049`, revisión `0103`, interfaz/uso del fabricante e informe de función de 382 bytes. Mixed Light, F/Pro y transportes inalámbricos siguen en investigación. Otros dispositivos físicos necesitan adaptadores propios verificados; una geometría de vista previa no establece compatibilidad USB.

Respalda `data/`, sal del motor anterior desde la bandeja y extrae el portable nuevo a una carpeta con permisos de escritura. Conserva tu propio `data/`; nunca lo sobrescribas con la configuración inicial limpia del archivo. Abre el editor junto al motor. Si los efectos están pausados, desmarca **Pausar iluminación y captura** en Ajustes y guarda. Se conservan las decisiones intencionales de pausa y permisos.

Los ZIP portable/fuentes para Windows y sus sumas SHA-256 se publican mediante la ejecución de GitHub Actions de la etiqueta de versión validada, tras las comprobaciones de software. Los fixtures nunca escriben iluminación ni inyectan entrada. Consulta [validación](VALIDATION.md) y las [notas en inglés](../en/RELEASE.md).
