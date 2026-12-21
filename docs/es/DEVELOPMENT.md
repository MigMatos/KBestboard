# Desarrollo y publicación

## Flujo local

Windows x64 requiere Rust/MSVC 1.88+, `fxc.exe` de Windows SDK, compilador .NET Framework 4.8 y Python 3.11+. El motor puede usarse/probarse por separado en otros sistemas. Ejecuta `scripts/build.ps1 -Release`; `-Offline` sólo con dependencias en caché. El script genera el icono propio, compila el shader e integra cinco catálogos. Los generados quedan ignorados.

```powershell
cargo fmt --all -- --check
cargo test --workspace --locked --release
cargo clippy --workspace --locked --release -- -D warnings
python scripts/check_locales.py
python scripts/check_publication.py
python tests/integration.py --host dist/KBestboard-1.2.1/kbestboard-host.exe --output test-output/local
python tests/api_v11.py --host dist/KBestboard-1.2.1/kbestboard-host.exe
python tests/portability.py --host dist/KBestboard-1.2.1/kbestboard-host.exe
python tests/startup.py --host dist/KBestboard-1.2.1/kbestboard-host.exe
```

Los fixtures usan `--no-lighting`, canal propio y datos temporales. `--test-signals` permite colas de consentimiento/teclas **sólo con salida física deshabilitada**; no es vía de acceso de producción. Captura requiere escritorio local interactivo y ventana determinista, no imágenes de apps privadas. La calibración física no es una regresión de software.

El fixture de arranque omite `--test-signals` y compila clientes de consola con el puente del editor de producción. Verifica el acceso del editor adjunto, el error inmediato con la ubicación del motor desde otra carpeta, el rechazo de otras operaciones internas y la conservación de los permisos. Los fixtures RGB simulan `ERROR_NO_SUCH_DEVICE` (`433`) y verifican descriptores sin abrir hardware. Para un inventario local independiente de sólo lectura, usa `--diagnose-devices --no-lighting --out device-diagnostics.json`; termina antes del arranque normal y nunca abre un identificador HID con acceso de escritura.

## Documentación y privacidad

Los manuales van emparejados en `docs/en` y `docs/es`; actualiza ambos. `AGENTS.md` conserva la regla. Mantén las cinco listas de claves alineadas. Ajustes personales, asistentes, credenciales, capturas, paquetes descargados y builds históricas quedan en carpetas privadas ignoradas.

Añade a Git sólo fuentes revisadas. El ZIP fuente se obtiene de `git ls-files` y se revisa; el portable permite binarios, ejemplos/manuales públicos, atribución y configuración segura. No se sube el workspace recursivamente. No se incluyen productos de compilación, archivos originales del fabricante ni ajustes del usuario en el primer commit.

## GitHub Actions

Pull requests y `main` compilan/prueban sin escritura. Una etiqueta `v<versión del workspace>` activa un job separado de release cuando pasa la compilación. Acciones fijadas por SHA completo, sin credenciales persistentes en checkout; sólo release recibe `contents:write`. Se publican ZIP portable, fuentes versionadas y SHA-256.

Para actualizar, cambia versión/rutas, notas y ambos manuales juntos. Envía la etiqueta correspondiente tras validar fuentes/privacidad. No llames compilación de Actions a una local: la procedencia del artefacto debe corresponder al job real.

## Estabilidad de captura y salida

La captura y el renderizado no heredan el límite físico USB. El bucle toma muestras al ritmo solicitado/adaptativo; los envíos físicos mantienen su propio plazo. Las muestras de monitor llevan su relación de aspecto al posprocesado portable opcional `screen_spatial`: la memoria de esquinas no retrasa el negro completo y el suavizado adaptativo deja pasar inmediatamente destellos fuertes/locales. Estas opciones empiezan desactivadas en perfiles existentes y no cambian el modo ni el recorte de captura. Las pruebas del núcleo cubren geometría espacial, caducidad de esquinas, destellos negros/blancos y validación compatible con configuraciones anteriores.

Los recursos nativos de audio/vídeo viven en un único proceso supervisado `--capture-worker --no-lighting` del ejecutable del motor. Este modo privado se selecciona antes del arranque normal y no inicializa iluminación, bandeja, hooks de entrada ni IPC público. El padre usa canales anónimos heredados, JSON acotado con prefijo de longitud e identificadores de revisión/fuente. Comparte fuentes equivalentes, conserva las muestras recientes y realiza suavizado/composición de forma independiente. Un objeto Job de Windows termina el hijo al cerrarse el padre. Un supervisor de progreso de cuatro segundos y tres reintentos con espera contienen excepciones nativas y llamadas bloqueadas; cambiar de fuente o usar `retry_capture` interno restablece los reintentos. No intentes capturar excepciones nativas ajenas con `catch_unwind` de Rust.

RGB usa un buzón con el último frame, plazos monotónicos sin ráfagas de recuperación, una ventana de tiempos USB de cuatro segundos y recuperación gradual de frecuencia. Las comprobaciones de descriptor y el bloqueo exclusivo siguen siendo obligatorios al reabrir. La cancelación se solicita al hilo dedicado de E/S síncrona; el dispositivo/bloqueo anterior sigue bajo su propiedad hasta terminar la operación. Una E/S no cancelable impide reabrir en lugar de permitir emisores simultáneos. El registro asíncrono de diagnóstico está acotado.

Ejecuta `python tests/reliability.py --host dist/KBestboard-1.2.1/kbestboard-host.exe` para los fixtures aislados de cierre y bloqueo del auxiliar. `--capture-test-fault exit|hang` exige `--no-lighting` y `--test-signals`; no es una interfaz de recuperación de producción. Los fixtures de Rust usan dispositivos de salida simulados y tiempo virtual para saturación, éxito lento, clasificación de reintentos, frames nuevos tras reabrir y recuperación de frecuencia. Nunca abren USB. La regresión de captura de ventana sigue en `tests/capture_v11.py` con su ventana determinista.
