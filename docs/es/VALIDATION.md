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

## Comprobaciones de regresión de estabilidad

La versión 1.2.1 añade fixtures de descriptores/interfaces con identidades de unidades/equipos independientes, rechazo de interfaces de mouse y otros modelos, y una desconexión `ERROR_NO_SUCH_DEVICE` simulada. Ninguna instancia USB personal, número de serie ni ruta del equipo es criterio de compatibilidad. `tests/startup.py` comprueba el puente del editor de producción desde dos carpetas de instalación sin `--test-signals`, conservando la autenticación de procesos y los permisos. La integración IPC comprueba pausa/reanudación guardada y el ejemplo de captura portable. El flujo de publicación también prueba el núcleo de efectos en Linux sin dependencias de Windows/USB.

Los cambios de estabilidad añaden pruebas de sustitución por el último frame, plazos vencidos sin ráfagas, reintentos limitados, decisiones de cancelación, desconexión durante la espera, transferencias lentas correctas, recuperación con un frame nuevo tras cerrar el dispositivo anterior, caducidad de tiempos atípicos y límites globales sobre sustituciones externas. El workspace contiene ahora 61 pruebas de Rust.

`tests/reliability.py` cierra o bloquea deliberadamente sólo el proceso hijo de captura, verifica que continúan la animación independiente y el IPC, agota los tres reintentos con espera, prueba el reintento explícito y comprueba que el hijo termina al cerrarse el padre. Ambos casos usan `--no-lighting --test-signals`. Estas comprobaciones validan la contención de software, no la cancelación de un controlador USB ni una frecuencia garantizada ante cualquier carga del sistema. El fixture real de captura de ventana sigue cubriendo recortes, respaldo al minimizar y fuentes independientes de plugins. La fluidez física sigue siendo una observación separada en el dispositivo confirmado.
