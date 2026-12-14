# Validación de la versión

La versión 1.2.0 se comprobó con pruebas de software aisladas en Windows antes de publicarse:

- 44 tests de Rust entre motor, host y puente opcional; formato y Clippy sin advertencias.
- Integración IPC/configuración/editor: conflictos de revisión, paquetes inválidos, propiedad de vista previa, persistencia, cuatro pestañas y diálogos de transiciones/ciclos/acciones.
- Consentimiento API, tokens vinculados al proceso, caducidad/revocación, aislamiento de teclas reservadas, frames parciales, mezclas por tecla y cambios rápidos de escena.
- Captura de una ventana de prueba con recortes izquierdo/derecho, respaldo al minimizar y fuente independiente para el plugin.
- Cinco idiomas offline, conservación de variables de formato, selección de grupos y conservación de nombres escritos por el usuario.
- Layout personalizado de 104 teclas y pruebas del motor con 61/87/94/104/108/128 teclas; geometrías personalizadas o de investigación nunca habilitan acceso físico.
- La vista previa animada visible midió aproximadamente 55,7 repintados por segundo en el escritorio local. Es una observación, no una garantía. La prueba coloca su ventana delante para evitar que Windows limite el renderizado por oclusión.
- Comprobación de privacidad de archivos versionados y documentación emparejada en inglés/español.

Todas las pruebas de software deshabilitan iluminación física; no incluyen escrituras HID ni entrada sintética. La investigación de paquetes del fabricante usa solo extracción estática. Las traducciones iniciales y variantes investigadas requieren revisión comunitaria/física. GitHub Actions repite las comprobaciones de versión; su ejecución es el registro definitivo de la build publicada.
