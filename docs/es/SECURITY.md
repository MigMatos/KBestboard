# Modelo de seguridad y reportes

La compilación remapea rutas del compilador. El comprobador de ZIP rechaza rutas del workspace/perfil de usuario incrustadas en ejecutables y verifica todos los hashes y valores seguros de primer arranque. Fuentes y recursos generados se comprueban por separado antes de publicar.

KBestboard es una aplicación local del usuario, no una barrera contra código de la misma cuenta de Windows. Un administrador o programa que pueda reemplazar binarios/datos del portable queda fuera de esa frontera. No guardes tokens ni perfiles personales en el repositorio público.

## Límites aplicados

- Los canales rechazan clientes remotos y usan ACL de usuario/sesión. Windows proporciona PID, creación y ejecutable, no metadatos declarados.
- Editor/debug/permisos aceptan los ejecutables del portable, más un fixture explícito sin hardware. Aplicaciones requieren consentimiento y sesión ligada al proceso. Revocar, salir o caducar detiene control.
- Plugins no modifican teclas fuera de reserva aprobada y política del perfil. Un layout JSON no amplía la lista USB. Sólo recibe salida el descriptor/revisión/reporte exacto compilado.
- Los efectos de expresión están acotados y no ejecutan código nativo ni I/O. Se validan peticiones/configuración, capas, frames, layouts y regiones. Registros y contadores cliente/operación tienen límites; se filtran controles y textos excesivos.
- La publicación revisa archivos versionados, pares de manuales, patrones de credenciales y rutas personales. ZIP fuente usa Git; portable usa lista permitida y ajustes iniciales seguros. Se excluyen registros, respaldos, estado de asistentes y paquetes del fabricante.
- CI sólo lee el repositorio al compilar. Etiquetas validadas pasan a un job de publicación con escritura; acciones fijadas por commit y sin interpolar texto de PR en shell.

## Correcciones centradas de 1.2

El mapa de contadores podía crecer con identificadores cliente/operación arbitrarios. Ahora limita texto y mantiene como máximo 256 contadores, con anillo/errores acotados. Validación de layouts y comprobación final de transporte impiden que elegir geometría/leyendas habilite USB desconocido. El puente acota aritmética temporal y lecturas locales; reinstalar reconoce nombres antiguos/nuevos.

Es una revisión centrada de fuentes y fixtures locales, no una certificación de pentest exhaustivo ni de todo comportamiento Windows/controladores. No se ejecutan instaladores del fabricante para investigar. La comprobación física es independiente de CI y no se habilita con una etiqueta JSON.

Usa reportes privados de vulnerabilidad de GitHub si están disponibles. Si no, abre una incidencia con componente/versión y descripción mínima sin datos privados; no publiques credenciales, perfiles, registros brutos ni material que afecte a terceros. Adjunta un fixture pequeño cuando sea posible.
