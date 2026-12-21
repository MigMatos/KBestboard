# Aplicaciones, plugins y API local

## Conexión y consentimiento

El canal compatible con clientes anteriores es `\\.\pipe\K500Studio-<SID del usuario>`, local y limitado por ACL. Cada JSON UTF-8 lleva longitud little endian de 4 bytes; máximo 8 MiB. Lee la respuesta igual y confirma con byte `01` antes de cerrar. Las respuestas tienen `ok` y `result` o `error`. Reintenta un canal ocupado y limita transferencias a tres segundos. `examples/k500_api.py` usa la biblioteca estándar, heartbeat y cierre con context manager.

Solicita desde un proceso duradero:

```json
{"op":"api.authorize","id":"org.example.app","name":"Example","kind":"application","keys":[]}
```

Un plugin usa `"kind":"plugin"` y los IDs explícitos de teclas. El ID admite ASCII, números, punto, guion y guion bajo, hasta 128 caracteres. El motor obtiene PID, creación y ruta reales del canal; no confía en valores declarados.

Repite cada 500 ms mientras `status` sea `pending`. Aprobado devuelve `session`; rechazado no entrega token. Opciones: permanente, sesión actual del motor, 1–8760 horas o rechazo. La solicitud caduca a los 120 segundos. El token no se puede trasladar a otro PID. Envía heartbeat cada 1,5 s; cinco segundos sin tráfico, salida, revocación o caducidad detienen el control. El permiso persistente identifica ruta, no firma. Scripts de un intérprete comparten identidad: usa ejecutable propio para distribución independiente.

## Operaciones

Incluye `session` en todas:

| Operación | Campos y conducta |
|---|---|
| `api.capabilities` | Motores, scripts, mezclas, layout/orden, reserva y límites. Consulta en vez de fijar cantidad de teclas. |
| `api.heartbeat` / `api.close` | Renueva/libera sesión. |
| `api.get` | Grupo propio, perfiles y revisión; compara campos/IDs ausentes para detectar cambios manuales. |
| `api.put` | `profile`, `revision`: crea/reemplaza subperfil completo. |
| `api.patch` | `profile_id`, `patch`, `revision`: mezcla objetos recursivamente; listas/escalares/null reemplazan. No cambia ID. |
| `api.delete` | `profile_id`, `revision`: elimina un hijo. |
| `api.activate` | `profile_id` o null, `revision`: selecciona/desactiva hijo. |
| `api.frame` | `colors`: una tripleta RGB 0–255 o null por tecla del layout actual. Null por tecla conserva lo inferior; null completo libera el frame. Opcionales `blend`, `opacity`, `blends` (ID válido/null por tecla). Caduca a los cinco segundos incluso con heartbeat. |

Las escrituras devuelven nueva `revision` del grupo y avisos. Relee ante conflictos; no sobrescribas cambios del usuario con copias viejas. Motores ausentes se omiten con aviso; datos inválidos rechazan la escritura. No hay push: consulta `api.get` a ritmo útil. Límites: 128 grupos, 64 hijos/grupo, 32 capas/escena y 32 acciones/perfil. Usa el prefijo del ID de aplicación en subperfiles globalmente únicos. No se editan otros grupos, perfiles del usuario, ajustes globales, macros ni remapeos. Las operaciones internas de editor/permisos/debug rechazan terceros.

```python
from k500_api import Client, layer, profile
with Client("org.example.app", "Example") as api:
    group = api.group()
    item = profile("org.example.app.main", "Main", [layer("breathe", (0, 1, .5))])
    item["scene"]["layers"][0].update(period_ms=2200, intensity_min=0, intensity_max=1)
    result = api.put(item, group["revision"])
    api.activate(item["id"], result["revision"])
    # Mantén viva la aplicación mientras use iluminación.
```

## Modelo

Requiere `id`, `name`, `rules:[]`, `scene:{name,layers,blackout:[]}`, `assignments:{}` y `remaps:{}`. `entry`, `exit`, `settings`, `plugins`, `actions` reciben valores validados por defecto. Blackout se aplica después de acciones/overlays. Los grupos se conservan separados, pero controlan sólo con proceso/sesión activos. Eliminarlos revoca acceso. El apagado de pantalla y la prueba del editor tienen prioridad.

`settings.enabled` activa overrides. `brightness`, `render_fps`, `device_fps`, `capture` en null heredan. `brightness_min`, `brightness_max`, `brightness_min_threshold` conservan tono y negros intencionales; `load_compensation` admite 0–0,9 y empieza desactivado. Las frecuencias están sujetas al ritmo útil y USB.

Captura: `video_fps` 1–60, `audio_fps` 5–120, `monitor`, `follow_active_monitor`, `region:[x,y,ancho,alto]` normalizada/null, `fallback` RGB 0–1, `audio_device`, ejecutable opcional `audio_application`, `application`, `application_foreground_only` y `smoothing_ms`. Audio por proceso depende del SO. Una ventana ausente/minimizada usa respaldo. Configuraciones iguales comparten trabajo; fuentes diferentes de vista previa/plugins se aíslan.

Posprocesado opcional de captura: `spatial_content_aspect` (null o 0,25–4; 1 para contenido cuadrado centrado), `spatial_edge_hold_ms` (0–2000) y `fast_transients` (false de forma predeterminada). El relleno solo afecta celdas laterales oscuras: interpola los cuatro últimos colores de esquina, conserva muestras ausentes durante el tiempo indicado y desvanece en 100 ms; un apagado completo real se conserva inmediatamente. Nunca cambia `application`, `monitor` ni `region`. Los límites simétricos inferidos pueden ensancharse sin estrecharse en escenas con pocos elementos. `fast_transients` omite el suavizado en negro completo y cambios de canal de al menos 0,25. `api.capabilities.capture_features` anuncia `spatial_fill` y `fast_transients`. La captura y el renderizado tienen ritmo independiente del límite físico; la salida sigue respetando ese límite y utiliza el cuadro más reciente.

## Reservas y horarios

`plugins:{mode:"none|all|selected",ids:[],windows:[]}` empieza en none por perfil. Cada horario tiene `plugin_id`, `days` (lunes=0), `start_minute`, `end_minute`, `from_date`/`through_date` opcionales (`AAAAMMDD`). Varios horarios se unen; inicio mayor que fin cruza medianoche. Sin horarios se permite siempre que el modo lo autorice. Cada subperfil puede tener política propia.

Plugins usan la misma API, pero el recorte final intersecta teclas de sesión y reserva aprobada. Ampliar exige nuevo permiso. Inversión/multiplicación usan los colores inferiores reales. Reservas superpuestas se componen en orden de grupos. No se obtiene firmware/HID bruto. Ejemplo: `examples/v11_plugin.py`; [puente Claude](CLAUDE.md).

## Acciones y transiciones

Acciones: `id`, `name`, `enabled`, `keys`, `event` (`press|release`), `shape` (`circle|cross|square|diamond|keys|all|row|column`), `origin` (`pressed|center`), `duration_ms` (50–60000), `delay_ms`/`cooldown_ms` (0–60000), `radius`, `blend`, `opacity`, `idle`/`transitions` (`overlay|replace|ignore`) y 1–8 `layers`. Vacío dispara cualquier tecla; un acorde requiere todos los miembros. Máximo 32 ejecuciones; se ignora entrada sintética y no se registra texto.

Entrada/salida: `enabled`, `effect`, `duration_ms` (0–60000), `reverse`, `palette`, `color_style`, `origin`/`origin_keys`. Efectos: none, fade, radial, square, diamond, random, wipe, rgb o `script:<id>` instalado. Color: preserve, single, rainbow, wave, random. Origen: center, retained, target_lit/unlit, source_lit/unlit, selection. Las teclas compartidas sobreviven a cambios diferenciales. Consulta [efectos](EFFECTS.md) y el modelo fuente para el esquema completo.

## Diagnósticos de estabilidad

El campo interno del editor `status.paused` comunica la pausa global guardada independientemente de la conexión USB. No concede acceso a la API externa ni cambia automáticamente la pausa elegida por el usuario.

El ajuste global `settings.device_fps_limit` es opcional (`null` o 1–20 Hz). El valor predeterminado `null` conserva el comportamiento anterior. Limita todas las solicitudes de salida física, incluidos los subperfiles externos, sin cambiar `render_fps` ni los ajustes de captura. No es una sustitución de subperfil: el valor global `device_fps_limit:15` limita el `device_fps:30` de un subperfil a 15 Hz antes de la adaptación del transporte.

Las operaciones internas del editor `status` y `dev.status` añaden `capture_worker` (`phase:idle|running|recovering|faulted`, `pid`, `restarts`, `error`, `last_progress_ms`). La operación interna `retry_capture` restablece los reintentos de captura. Estas operaciones siguen restringidas al editor/motor de confianza; los clientes externos conservan `api.*`.

El estado de iluminación conserva los campos existentes y añade `phase:disconnected|streaming|recovering|blocked|faulted`, `retry_attempts`, `recoveries`, `replaced_frames`, `rate_limit_hz`, `last_send_age_ms`, `frame_age_ms`, `guard_ms` y `schedule_late_ms`. `last_send_age_ms` es null antes de la primera transferencia correcta; los campos en milisegundos describen duraciones locales monotónicas. `last_transfer_ms` y `p95_transfer_ms` miden sólo la llamada HID, excluyendo la comprobación del controlador original. La frecuencia medida `actual_hz` pasa a cero después de tres segundos sin envíos correctos; la supresión de duplicados puede reducirla en escenas estáticas.
