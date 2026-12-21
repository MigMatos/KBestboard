# Manual de usuario

## Arranque y permanencia

Extrae el ZIP portable antes de abrir `KBestboard.exe`; no lo ejecutes desde el archivo comprimido. El primer inicio pregunta por el arranque con Windows del usuario actual. El editor puede cerrarse mientras el motor permanece en la bandeja. Usa **Salir del motor** para detenerlo. No requiere servicio ni instalación como administrador. Si mueves el portable, desactiva y reactiva el inicio en Ajustes para actualizar la ruta.

Perfiles y ajustes están en `data/config.json`, permisos en `data/permissions.json`, efectos del usuario en `data/effects/`, layouts opcionales de vista previa en `data/layouts/` y registros locales en `data/logs/`. Respalda `data/` antes de actualizar. No lo adjuntes a incidencias sin revisarlo y eliminar datos privados.

## Conectar

Sólo la revisión cableada RGB del K500-B94 con descriptor confirmado admite salida física. Debe estar preparado el modo streaming/música y cerrados otros controladores de iluminación. Pulsa **Conectar RGB**. No se prueban comandos arbitrarios en dispositivos desconocidos. Reconectar puede exigir preparar otra vez el modo. Bluetooth/2,4 GHz, Mixed Light y revisiones Pro/F no se consideran automáticamente el mismo transporte.

## Perfiles y capas

Seleccionar cambia la edición; **Usar perfil** cambia el teclado activo. **Automático** recupera reglas de aplicaciones. General es el respaldo. El selector principal muestra perfiles del usuario y cabeceras de grupos, sin aplanar subperfiles externos. Elegir un grupo abre un selector hijo al lado. Extensiones administra/revoca grupos externos.

Añade efectos como capas o reemplaza explícitamente una composición con una escena. El inspector separa color, animación, zona y fuente. Máscaras/exclusiones eligen teclas; **Mantener apagadas** impone negro al final. Hay reemplazo, suma, multiplicación, pantalla, máximo, referencia de brillo, conservación de color, diferencia e inversión. **Configurar selección** crea un borrador reversible.

Respiración tiene periodo completo y mínimos/máximos. Cada paso de ciclo admite varias capas y se repite en orden. Entrada/salida y su línea temporal están junto a la vista previa; el inspector configura duración, origen, forma y color. Las acciones admiten pulsar/soltar teclas o combinaciones, retraso, cooldown y políticas de mezcla. Macros/remapeos no se muestran en esta versión.

## Vista previa y captura

La vista muestra colores lógicos antes del techo USB. **Ver cambios en el teclado sin guardar** presta temporalmente el borrador al motor; desactivar, minimizar, cerrar o perder el heartbeat recupera el guardado. Guardar es explícito. Cerrar con cambios ofrece guardar/descartar/continuar.

La configuración del perfil puede sustituir brillo, frecuencia, audio de dispositivo/proceso y captura de monitor/ventana. La región se normaliza respecto a la fuente: arrastra o escribe porcentajes. Fuentes ausentes/minimizadas usan respaldo. Fuentes iguales se comparten; las diferentes de plugins/vista previa se aíslan. La captura normal no guarda grabaciones ni imágenes.

El idioma de interfaz es independiente de las leyendas. Ajustes ofrece inglés, español, coreano, chino simplificado y ruso. Auto usa el idioma de entrada de Windows como aproximación; selecciona una variante si las teclas difieren. Los layouts personalizados siguen limitados a vista previa. Elegir un JSON no habilita un transporte físico desconocido.

## Problemas

Si abrir otra copia portable muestra un error de acceso a la API, puede seguir ejecutándose un motor desde otra carpeta. El editor ahora identifica esa carpeta y ofrece **Abrir editor del motor activo** sin solicitar consentimiento de API. Para cambiar de copia, sal primero del motor existente desde su bandeja y abre el `KBestboard.exe` deseado. Mantén juntos editor y motor; no borres permisos ni concedas acceso de plugin al editor para evitar este error.

El estado en vivo del editor muestra **Iluminación en pausa · Revisa Ajustes** mientras está activa la pausa global guardada. Revisa **Pausar iluminación y captura** en Ajustes: al estar marcado, los efectos permanecen detenidos aunque el USB esté conectado. Desmárcalo y guarda para reanudar.

Para identificar el teclado conectado sin enviar informes de iluminación, ejecuta esto desde la carpeta portable:

```powershell
.\kbestboard-host.exe --diagnose-devices --no-lighting --out device-diagnostics.json
```

Esto lee descriptores HID y termina antes de iniciar el motor, observador de entrada o captura. `confirmed_count: 1` indica que se encontró exactamente una interfaz RGB confirmada; `revision_hex: "0103"` identifica la revisión compatible. Un conteo cero o error de descriptor no confirma otro modelo. Un mouse de la misma marca no se selecciona como teclado: deben coincidir VID/PID, revisión, interfaz, uso y longitudes de informes. Esta consulta no determina si está preparado el modo streaming/música. Si el dispositivo USB desaparece con `0x800701B1` (`ERROR_NO_SUCH_DEVICE`), la recuperación limitada ahora reabre sólo la interfaz original con descriptor validado; si se agotan los reintentos, reconecta manualmente.

Para una salida estable, configura **Límite RGB global (incluye subperfiles externos)** en **15**. Este techo también se aplica cuando una aplicación solicita una frecuencia superior; efectos y captura conservan sus ajustes independientes. La frecuencia solicitada no garantiza el rendimiento USB ni el refresco interno del LED. Las configuraciones anteriores sin este límite opcional conservan su comportamiento.

La captura funciona en un proceso oculto y supervisado. Si la captura nativa se cierra o deja de responder, el motor RGB continúa usando el respaldo configurado. Los reintentos esperan 0.5, 1 y 2 segundos; tras tres reintentos fallidos, usa **Reintentar captura** en Ajustes o cambia la fuente. Cerrar el motor también cierra su proceso de captura. La captura no guarda grabaciones ni imágenes.

Los errores USB transitorios usan las mismas esperas limitadas y revalidan la interfaz y el descriptor originales. **Desconectar RGB** cancela la recuperación. Un conflicto con el controlador del fabricante o un dispositivo diferente/no verificado detiene la salida. Una transferencia lenta que termina correctamente ajusta el ritmo en lugar de desconectar permanentemente. Si el controlador no termina la cancelación, el estado indica una operación bloqueada e impide un segundo emisor; podría ser necesario desconectar físicamente el dispositivo.

`Ctrl+Shift+D` muestra frecuencia USB medida, jitter, antigüedad del frame, frames sustituidos, fase de conexión y fallos del proceso de captura. Los colores sin cambios pueden enviarse sólo una vez por segundo. Los registros de `data/logs/` rotan localmente e incluyen arranque, recuperación y errores de Rust; revisa sus datos privados antes de compartirlos.

Si RGB no conecta, revisa descriptor/revisión exactos, modo streaming y otros controladores. `Ctrl+Shift+D` abre el estado local de desarrollo. Solicitar una frecuencia no garantiza ese rendimiento USB; manda el tiempo de transferencia. No cambies firmware por el de otro modelo para intentar hacerlo compatible.
