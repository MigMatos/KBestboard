# Compatibilidad y evidencia

## Identificadores encontrados en el software oficial

La extracción de INI sin ejecutar instaladores encontró estos identificadores de los paquetes; no equivalen a descriptores comprobados:

| Paquete | VID:PID por cable | VID:PID inalámbrico |
|---|---|---|
| B94 Mixed/ARGB | `258A:002A` | No declarado |
| B94 RGB | `258A:0049` | No declarado |
| F-B94W | `258A:010C` | `3554:FA09` |
| Pro del catálogo por cable | `258A:010C` | `3554:FA09` |
| Aplicación del paquete Pro-B94W | `258A:010C` | `3554:FA09` |

El Pro del catálogo por cable contiene una configuración titulada Pro-B94W; el paquete inalámbrico incluye una denominada K98 PRO. Esas etiquetas no identifican por sí solas el controlador. El ejecutable de firmware se excluyó de la extracción y nunca se ejecutó.

Las configuraciones RGB inglesa, rusa, tailandesa y coreana tienen 94 teclas; la española tiene 95, incluida la tecla ISO adicional. `k500-b94-ansi-preview` y `k500-b94-mixed-preview` son vistas previas derivadas únicamente de rectángulos y mapas numéricos. No habilitan salida física. Se desconocen los colores exactos de los emisores Mixed Light; su vista previa no reproduce un arcoíris físico comprobado.

`k500f-b94w-preview` añade la geometría de 94 teclas del paquete, y `k500-pro-b94-preview` su configuración brasileña de 95 teclas. También son solo vistas previas: los archivos regionales no prueban la geometría ni el orden LED de una unidad comercial concreta.

## Salida física

El transporte RGB compilado exige VID `258A`, PID `0049`, revisión `0103`, colección/usage y feature report de 382 bytes. Importan todos. Existe evidencia local anterior del flujo RGB temporal y verificación parcial del mapa de esa unidad; esta versión no afirma pruebas físicas nuevas. Detección automática significa comprobar descriptor, no adivinar por el nombre.

Las leyendas incluidas ES/EN/RU conservan geometría, IDs y orden LED. Sirven para el layout conocido con otras leyendas/idiomas de entrada, pero no demuestran que todas las ediciones regionales compartan controlador. ISO/ANSI/ABNT2 pueden cambiar forma/cantidad/cableado; un JSON visual no elude la lista permitida.

## Variantes

| Modelo | Evidencia primaria | Estado |
|---|---|---|
| K500-B94 Mixed Light | El fabricante indica cable, 94 teclas y ABNT2; separa aplicación ARGB/mixta de RGB. | Investigación. Emisores de color fijo son una capacidad candidata; mapa exacto y brillo por tecla no comprobados. |
| K500F-B94W | El catálogo oficial tiene paquete trimodo distinto de K500F-B81/B81W y Ultra. | Investigación. Falta confirmar sufijo exacto, descriptor cableado y paquetes. |
| K500 Pro-B94 cableado | Catálogo separa aplicación cableada RGB de Pro-B94W. | Investigación. Geometría parecida no demuestra protocolo igual. |
| K500 Pro-B94W | La página oficial indica USB/Bluetooth/2,4 GHz y paquete propio. | Investigación por transporte; sin salida inalámbrica. |
| K500F listado de 81 teclas | El fabricante indica 81 teclas y cable. | Geometría diferente; no confundir con F-B94W. |
| K500-B61 ISO | Existe modelo ISO oficial independiente. | Geometría distinta; vista previa/desarrollo de adaptador. |

## Paquetes examinados como datos

Se consultó el catálogo chino oficial en lectura para modelos/configuraciones K500. Se descargaron aplicaciones Mixed/ARGB, RGB, F-B94W, Pro-B94 cableado y Pro-B94W en una carpeta privada ignorada. Su estructura y configuraciones pueden examinarse sin ejecutar instaladores. No se ejecutó firmware ni se usó para presumir comandos temporales seguros. No se redistribuyen paquetes, recursos extraídos, código de instalador ni parámetros firmados de descarga.

Nombre/configuración o presencia de APIs HID **no** demuestran significado del paquete, streaming por tecla, temporalidad ni orden LED. La falta de evidencia mantiene el transporte bloqueado. El motor reutilizable y proyección de emisores fijos preparan la frontera; no habilitan modelos silenciosamente.

Fuentes: [catálogo oficial](https://www.machenike.com/offline/driverUnit), [Mixed Light](https://global.machenike.com/products/k500-b94_mixed-light), [K500F](https://global.machenike.com/products/k500f), [Pro](https://global.machenike.com/products/k500pro), [B61 ISO](https://global.machenike.com/products/k500-b61-iso). La consulta directa global tuvo certificado caducado; el portal chino funcionó con validación TLS normal.

## Para habilitar otro adaptador

Proporciona descriptores de lectura, edición/layout exactos, documentación de reportes o captura acotada de una operación temporal conocida, mapa de teclas/LED y pruebas del codificador. Mantén separada evidencia cableada, receptor y Bluetooth. El mantenedor debe revisarla y comprobar hardware con autorización independiente antes de ampliar la lista compilada. No cambies firmware de otro modelo para investigar compatibilidad.
