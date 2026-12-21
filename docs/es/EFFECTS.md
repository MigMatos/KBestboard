# Crear efectos portables

## Capa incluida

Usa `examples/k500_api.py:layer()` o una capa exportada para obtener campos obligatorios. Los canales son flotantes 0–1; el host convierte a 0–255 al final. Campos comunes: `engine`, `enabled`, `palette` (1–16 colores), `color_mode`, `opacity`, `blend`, `brightness`, `intensity_min/max`, `speed`, `period_ms`, `angle`, `scale`, `reverse`, `seed`, `mask`, `exclude_mask`, `activity`, `cycle_steps`.

`period_ms:0` usa velocidad libre; si no, 50–600000 ms. Respiración completa una envolvente por periodo; mínimos/máximos son independientes del techo del dispositivo. Otros motores usan el periodo como unidad temporal. `cycle_palette`/`cycle_rgb` cambian color por ciclo. Cada `{name,cycles,layers}` admite 1–8 capas y 1–1000 ciclos; hasta 32 pasos en orden, sin anidar. `examples/v11-cycle-scene.json` combina color, mitades y onda.

Hay lienzo, respiración/arcoíris, onda, anillos, espiral, prisma, cometa, lluvia, fuego, aurora, estrellas, gotas, plasma, mosaico, radar, serpiente, órbita, confeti, tormenta, océano, lava, nieve, vórtice, explosiones, latido, parpadeo, barras/espectro/pulso/tono de audio, pantalla espacial/por zonas/dominante, reloj y pixel art. Consulta IDs exactos en `api.capabilities.engines` según la versión instalada.

## Paquete JSON de expresión

Mantiene API 1, distinta de la API local con permisos. Parte de `examples/aurora-custom.json` o `audio-orbits.json`, asigna ID seguro único e importa desde Extensiones, o guárdalo en `data/effects/` y reinicia. La capa usa `engine:"script:<id>"`. El paquete contiene `api_version`, `id`, `name`, `description`, `hue` e `intensity`.

Son programas de pila acotados: constantes y operaciones soportadas sobre `x`, `y`, tiempo, audio y semilla. Sin archivos, red, procesos, USB bruto ni código nativo. Máximo 128 instrucciones por expresión y 32 valores de pila. Los opcodes y validación están en `crates/core/src/script.rs`; los ejemplos muestran orden válido. Dividir por cero o fallar descarta esa capa con error visible, sin escribir una capa parcial.

## Composición

`normal` interpola, `add` suma saturando, `multiply` multiplica canales; `screen` y `max` evitan oscurecerlos. `brightness_mask` conserva tono inferior y modula intensidad; `brightness_max` sólo la aumenta. `color` combina tono superior con intensidad inferior. `difference`/`invert` usan colores inferiores reales. Opacidad determina cobertura.

Máscaras usan IDs del layout. `activity:lit|unlit` evalúa lo inferior antes de escribir. Blackout queda al final. Un plugin recibe además recorte final obligatorio de reserva. Así la misma expresión funciona en otras geometrías sin conocer paquetes de hardware.

## Pantalla/audio

`examples/capture-options.json` contiene un objeto portable de `settings` de perfil. Asígnalo a `settings` de un perfil (o envíalo con `api.put`) para habilitar relleno de bordes de contenido cuadrado, retención de esquinas de 250 ms y transitorios rápidos. Ajusta la fuente y las frecuencias de captura a la aplicación. Nunca habilita un adaptador físico; los perfiles anteriores conservan su comportamiento de captura. Los rangos y la consulta de capacidades se documentan en [API](API.md).

Audio admite orientación, ganancia, entrada mínima/máxima y piso. Pantalla admite `vivid`, alternativas para contenido oscuro (`dark_ratio`, `dark_color`, `dark_engine`, espera/fundido/ganancia) y RGB automático con sus tiempos. Fuente/suavizado pertenecen al perfil. Pixel art usa fotogramas de 17×6 píxeles RGB opcionales; reloj usa hora local. Ambos están acotados pero conservan ese diseño matricial en otras formas.

Para un motor nativo, mantén cálculo determinista/acotado, registra ID en `effects::ENGINES`, añade pruebas útiles y actualiza ambos manuales. Para otro teclado, crea adaptador/layout en lugar de fijar transporte dentro del efecto.
