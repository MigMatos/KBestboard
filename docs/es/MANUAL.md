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

Si RGB no conecta, revisa descriptor/revisión exactos, modo streaming y otros controladores. `Ctrl+Shift+D` abre el estado local de desarrollo. Solicitar una frecuencia no garantiza ese rendimiento USB; manda el tiempo de transferencia. No cambies firmware por el de otro modelo para intentar hacerlo compatible.
