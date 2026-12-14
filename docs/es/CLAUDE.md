# Indicador opcional para Claude Code

`kbestboard-claude.exe` es un puente de plugin voluntario. Muestra actividad/atención y límites informados en seis teclas reservadas del numérico B94 comprobado. No controla globalmente el teclado; habilítalo por perfil después de aprobar su solicitud independiente.

Ejecuta `kbestboard-claude.exe install` sólo si deseas integrarlo. Copia el puente en `%LOCALAPPDATA%\K500Studio\claude`, respalda y actualiza hooks del `.claude/settings.json` del usuario y añade su status line sólo si no existe uno propio. El directorio conserva el nombre anterior por compatibilidad; no se distribuyen ni versionan carpetas de configuración de asistentes.

`kbestboard-claude.exe uninstall` elimina sus hooks/status line con otro respaldo. No instala servicio, no habilita arranque global de Windows ni modifica perfiles ajenos. Los estados/registros son locales: no los publiques.

Usa IDs 16, 33, 50, 53, 92 y 93 del numérico de referencia. `+` indica trabajo/atención, cuatro teclas la cuota restante informada y la última el reinicio. Los límites pueden faltar según el payload emitido por Claude Code; el puente no extrae credenciales ni presume una suscripción. Otras geometrías deben consultar capacidades y definir su mapa, sin asumir este numérico.

Claude/Claude Code son productos de Anthropic; el proyecto no tiene su respaldo. La atribución del puente importado y su mantenimiento consta en CREDITS.md.
