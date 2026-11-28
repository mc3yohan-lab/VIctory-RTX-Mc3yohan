# VIctory-NVIDIA y nuestra RTX 4090 · 28 de noviembre de 2026

La primera comparación usó VIctory-NVIDIA `v2026.11.28.01` (`63b902f`) y la rama local `nvidia-rtx4090` en `e322d0a`. Más abajo se documentan las pruebas posteriores del launcher local y la revisión de `.03`. El criterio para elegir motor sigue siendo calidad gráfica en la oficina, la piscina y la lancha, seguida de 30 FPS renderizados durante 15 minutos de control con un mínimo de 20 FPS por ventana. [Prueba local anterior](rtx4090-informe-2026-11-27.md)

## Qué cambió en el fork

| Versión | Cambio relevante para la comparación |
|---|---|
| .8 | El autor recuperó la iluminación del agua y corrigió bloques oscuros, defectos de nubes y dominante violeta. También registró un coste de FPS. [Notas de .8](https://github.com/trustno1-coder/VIctory-NVIDIA/releases/tag/v2026.11.27.8) |
| .10 | Evita inicializar la generación de cuadros en las sesiones que arrancan con ella apagada, recupera la traducción de un shader submarino y permite limitar la concurrencia de la precarga. El shader submarino ya llegó a crear un pipeline en el registro de nuestra 4090. La calidad visual bajo el agua queda por comparar. [Notas de .10](https://github.com/trustno1-coder/VIctory-NVIDIA/releases/tag/v2026.11.27.10) |
| .28.01 | F1 permite elegir 1080, 720, 626 o 540 líneas internas para Series S. La salida sigue a 1080p y cambiar el tamaño requiere reiniciar. Con DLSS apagado el juego usa 720 líneas internas. La versión también reactiva la devolución de ranuras de texturas, el recambio de asignadores de comandos y la agrupación de pequeños búferes. [Notas de .28.01](https://github.com/trustno1-coder/VIctory-NVIDIA/releases/tag/v2026.11.28.01) |

El launcher local ya traduce shaders y precalienta los pipelines que registró la partida. En F1 interesa poder distinguir qué ajustes tienen efecto en el cuadro siguiente y cuáles requieren reiniciar. La opción de Series X `1080to1440` usa 1080p internos con salida a 1440p. Una prueba entre motores debe registrar ambas dimensiones, la consola emulada, el estado de la caché y los FPS renderizados. [Opciones del fork](https://github.com/trustno1-coder/VIctory-NVIDIA/blob/63b902fe1720a5188ee79d94a88c8de0470f6349/apps/victory/src/play.rs) · [Preparación local](../apps/victory-launcher/src/runner.rs)

## Cambios adaptados

El launcher integra ambos motores. Cada perfil guarda su elección y respeta la configuración y las cachés del motor correspondiente. Para comparar el rendimiento entre ellos también deben coincidir la escena y las resoluciones interna y de salida.

La comparación incluyó los ajustes para 8 GB de Yaekai, la gestión de versiones y perfiles de VILauncher, la reconstrucción de pipelines de Kemerd y las correcciones de texturas y descriptores de OP-lite. En la prueba de la 4090 se conservaron el nivel completo de los mipmaps y los pases de iluminación del agua. Se incorporaron perfiles independientes y una corrección de descriptores que se pudo reproducir localmente. [Comparación por repositorio y enlaces al código](rtx4090-informe-2026-11-27.md)

**Precarga de pipelines.** Con un libro sintético que referenciaba un shader ausente, el motor anterior indicó que había preparado un pipeline aunque el proceso comunicó que carecía de un pipeline de host. La segunda ejecución lo omitió. Se adaptó la corrección de Yorivel y se usa un registro de aciertos distinto para volver a verificar las entradas ambiguas de instalaciones anteriores. Se conservan la biblioteca del controlador y los fallos de compilador que ya estaban identificados. [Cambio de Yorivel](https://github.com/trustno1-coder/VIctory-NVIDIA/commit/5ed66db74f6d5c634a105f65f7803e61455f2db9) · [Prueba de la CLI](../apps/victory/tests/warm.rs)

**Texturas parcialmente residentes.** Al adelantar la vista de una textura hasta su primer mip residente, el límite de detalle sigue medido desde el mip cero de ese mismo recurso. En D3D12 WARP, con límite 3, las vistas ajustada y original devolvieron 48 y 64 antes del cambio, y 64 y 64 después. Con límite fraccionario 3,5 ambas devolvieron 72. El perfil de la partida con personajes poligonales tenía desactivada esta ruta opcional. La explicación de esa escena sigue abierta. Cambio adaptado del trabajo de BradRoland y fxceless. [Propuesta original](https://github.com/fxceless/victory-fork/pull/1210) · [Integración en VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA/commit/d8b258a455e50035369e934b597131c00881bceb) · [Implementación y prueba local](../crates/victory-gpu/src/tiles.rs)

## Observación en la RTX 4090

El SHA-256 del ejecutable oficial coincidió con el publicado. La prueba usó Series X con escena y salida a 2560×1440, DLSS y generación de cuadros desactivados, y copias privadas de los datos de partida. Se observó el menú F1 renderizado sobre el juego mediante su opción de apertura al inicio. El menú identificaba los cambios en vivo y los que requerían reinicio. La pulsación física de F1 quedó sin verificar.

Con caché fría, la captura de la ventana pasó de una ilustración de carga en color a una imagen casi blanca y luego recuperó la oficina. En muestras exteriores se observaron una cabeza ausente y un gorro desconectado del cuerpo. En otro arranque con caché procedente de una pasada anterior se reconocieron la patrulla y la familia antes de la oficina. El estado de la caché incluía imágenes, shaders y pipelines. La comparación no aísla el efecto del comando de precarga.

**Piscina.** La imagen de la versión oficial con caché reutilizada y listas rápidas activas corresponde al mismo plano de los dos bañistas con sombrero que en nuestra prueba tenía brazos facetados y superficies planas. Se distinguen la forma del ala del sombrero, el pelo, la piel, la tela, el relieve de las tumbonas y personajes de fondo. El contador de la imagen marcó **4,8 FPS**. En la oficina se observaron ventanas de 29–34 FPS en la pasada fría y en exteriores caídas a 3–5 FPS. Son observaciones de cinemáticas con carga de validación concurrente, a distinta resolución que los 1080p de la prueba anterior. La estabilidad durante 15 minutos, el rendimiento a igualdad de resolución y la comparación con Series S quedan abiertos.

**Listas rápidas.** Las dos pasadas de aproximadamente 218 segundos partieron de copias con huellas idénticas de 2.219 archivos de caché y diez archivos de perfil y partida. Se cambió únicamente el ajuste público `THIN`. Con el valor 1, la piel de la mujer con gafas se vio natural en dos planos. Con 0, en ambos apareció un mosaico magenta y verde, y en la piscina se vio una banda rosa sobre la espalda de la bañista. La geometría detallada de ambos bañistas apareció con los dos valores. Estos planos proceden de un arranque por variante. En esa configuración del motor oficial, desactivar `THIN` también deja sin uso la cola que agrupa los envíos, aunque el valor de `JOIN_PARTS` permanece en 8. El perfil de nuestro motor activa explícitamente los envíos asíncronos. [Experimento publicado en la RTX 5080](https://github.com/trustno1-coder/VIctory-NVIDIA/commit/5986a64dd766702cc3dea146ad29bf5e4331c196) · [Condición de la cola del fork](https://github.com/trustno1-coder/VIctory-NVIDIA/blob/v2026.11.28.01/crates/victory-gpu/src/queue/behind.rs#L748-L764)

**Resolución interna.** Con `THIN=1`, el mismo checkpoint y la misma caché de partida inicial, se probó `--res 1080to1440 --dlss off`. El motor confirmó escena 1920×1080 y salida 2560×1440. En el plano de los dos sombreros el contador marcó **15,9 FPS**. Se conservaron el pelo, la forma de los cuerpos y la tela. La fachada de fondo mostró menos detalle. El modo creó su propia imagen de resolución en caché y parte de la validación local se solapó con los recorridos. Los **4,8 y 15,9 FPS** son lecturas puntuales del mismo plano, insuficientes para estimar cuánto gana el recorrido completo o identificar por sí solas el cuello de botella.

El siguiente recuento incluye sólo muestras del título de la ventana con al menos 1.000 dibujos por cuadro. Hubo lecturas repetidas y la ruta era cinematográfica. Cada pasada duró unos 220 segundos.

| Escena → salida | Muestras | FPS mínimos | FPS de mediana | FPS máximos | Muestras bajo 20 |
|---|---:|---:|---:|---:|---:|
| 1440p → 1440p | 107 | 1 | 23 | 35 | 38 |
| 1080p → 1440p | 97 | 6 | 25 | 36 | 22 |

La ventana del fork desapareció al cerrarla, pero su proceso siguió activo y hubo que terminarlo después de verificar su identidad. Los 14 archivos personales de referencia y el perfil del launcher conservaron sus huellas. El cierre del proceso también debe resolverse antes de intercambiar motores desde el launcher.

**Elección del motor.** Se conserva el motor local como base a 1080p nativo. La versión oficial con listas rápidas activas sirve como referencia de materiales y ofrece DLSS y F1 desde un segundo perfil. Para adoptar otro motor por rendimiento hace falta una comparación repetida con las mismas dimensiones, ruta y condiciones de caché.

## Verificación de la rama local

En Windows pasaron `cargo check --workspace`, Clippy para todos los targets y todas las features con `-D warnings`, y la suite completa con un hilo de prueba (**1.220 aprobadas**). Las cuatro pruebas dirigidas de texturas incluyeron el muestreo gráfico D3D12 WARP que la suite habitual omite. Compilaron en release el motor y el launcher. Las comprobaciones usaron las dependencias bloqueadas y el modo offline. La auditoría de assets pasó. En el ejecutable release, una segunda precarga reintentó correctamente el pipeline sintético rechazado incluso con un registro antiguo, y omitió uno ya marcado como listo en el nuevo formato. La mejora de tiempos de juego de estas dos correcciones queda por medir.

## Perfiles del launcher y precarga en 1080p

El launcher guarda el motor como parte de cada perfil. El perfil local de calidad usa Series X, escala 1, espera de texturas y salida 1920×1080. En el motor VIctory-NVIDIA, el modo Series X sin DLSS usa escena 1920×1080 y salida 2560×1440. Con DLSS Calidad y generación 2×, el mismo motor midió **1706×960 → 2560×1440**. Las cachés de esos modos están separadas. El menú F1 conserva sus ajustes por modo y el launcher sigue el proceso hijo si el motor se reinicia. [Release externa y SHA-256](https://github.com/trustno1-coder/VIctory-NVIDIA/releases/tag/v2026.11.28.01)

En la prueba de presentación de Streamline 2.14.16 con la RTX 4090, 180 presentaciones de entrada produjeron 360 cuadros mostrados. En el juego se verificaron los vectores de movimiento, la profundidad y el primer present de generación con estado 0x0. Tras el reinicio de calentamiento, en el exterior se veían el personaje, los árboles y una columna de humo. Parte del primer plano seguía negra, con halos de color en algunos bordes. En esa muestra el panel marcó **3,5 FPS renderizados, 7 mostrados y 285,5 ms por cuadro**. Había precargas concurrentes. Esta medición comprueba la activación de FG y permite evaluar la imagen del fotograma. La meta de estabilidad se evalúa en una pasada de juego sin generación.

En el motor local se corrigió el registro de precarga para reintentar los pipelines que el driver no pudo crear. En la traducción real de este perfil había 25.784 shaders en caché y 201 incompatibles. Se comprobaron 94 archivos de entrada y se omitieron 16 por el límite de tamaño de lectura del traductor. Un pipeline que pasó 180 segundos sin responder quedó en cuarentena en la primera tanda de compilación.

## Tiempo de bloqueo al actualizar texturas

Se adaptó la propuesta de alexis27yt que acorta el bloqueo de la memoria del título al refrescar texturas. La ruta opcional `VICTORY_TEXTURE_SHORT_HOLD=1` suelta el bloqueo tras copiar los bytes necesarios. En la ruta directa identifica algunos cambios con ocho bytes de muestra. Cuando la muestra coincide, verifica el contenido completo. El camino predeterminado continúa disponible para comparar el coste. [Propuesta original #1078, bajo GPL](https://github.com/fxceless/victory-fork/pull/1078)

En una prueba de CPU en el i9-12900KF con nueve pares alternados y la precarga en curso, la espera mediana del escritor al cambiar un byte muestreado bajó de 0,506 a 0,307 ms en BC7 de 2048² y de 1,982 a 1,065 ms a 4096². El trabajo total del lector subió respectivamente de 0,493 a 0,830 y de 1,970 a 3,055 ms. La salida coincidió byte por byte. Se mantiene desactivada de forma predeterminada hasta medir su efecto en cuadros de juego.


## Comprobación del suelo y de las constantes de dibujo

El suelo del exterior también apareció oscuro en una referencia de Series X sin DLSS, con una cámara distinta. En el modo DLSS Calidad + FG 2× se repitió la escena con la copia de retorno de GPU a CPU habilitada. Las chimeneas, los árboles y el vehículo permitieron reconocer la localización en dos capturas. La superficie permaneció lisa y oscura. No se obtuvieron tres pares de imágenes con encuadre idéntico. Se conservó el ajuste de partida. La combinación alternativa Series S + DLAA y FG 2× alcanzó la inicialización de Streamline, pero se cerró durante la carga antes de la primera escena. El selector ofrece los dos modos de Series X comprobados en juego.

Se reprodujo un defecto independiente de los colores del suelo. Cuando una espera divide una lista de comandos, un descriptor de constantes puede seguir apuntando a una copia hecha para el segmento anterior. Dos dibujos con los mismos identificadores de tabla y valores sucesivos A y B leyeron A/A en el renderizador D3D12 de software de Microsoft (WARP). Al restaurar el estado se invalidan únicamente las tablas que necesitaron copiar esas constantes. El segundo segmento obtiene su propia copia y la GPU lee A/B. La tabla que solo contenía una vista de lectura conservó su ranura. La prueba usa la implementación de tablas y restauración de la propia rama. La relación de este defecto con una malla individual del juego requiere verificación en esa escena. [OP-lite](https://github.com/FilipGra24/OP-lite)

## Precarga de las escenas jugadas

La primera preparación a 1080p encontró 83.559 pipelines conocidos en el motor local. De los 3.049 registrados durante partidas, el driver creó 3.046 en procesos aislados, dos dependían de shaders de cómputo Wave64 sin traducción y un trabajador agotó el límite de 180 s. La fase aislada duró 1.329 s. El segundo paso tardó 565,7 s y confirmó los mismos 3.046. La biblioteca conservó su tamaño y fecha previos (274.594.010 bytes). En la RTX 4090, los pipelines con samplers estáticos se recrean por la ruta ya comprobada de este proyecto. El perfil de texturas utilizó `PORT_CONSTANTS=1`, `PORT_CONSTANTS_ORDER_ALONE=0` y espera de texturas, como en el A/B documentado. [Auditoría previa de samplers y constantes](rtx4090-informe-2026-11-27.md)

En VIctory-NVIDIA se tradujeron o recuperaron de la caché 25.760 shaders y quedaron 225 sin traducción. Se priorizaron los pipelines usados por este recorrido. Con el mismo perfil, la precarga selectiva procesó los 776 que faltaban en 138 s, con cero rechazos y cero trabajadores agotados. Su registro terminó en 2.073 de 2.073. El catálogo completo de 83.569 incluye pipelines que estas partidas no solicitaron. El registro de intentos del fork por sí solo no acredita que el driver aceptó cada entrada histórica. Cada motor utilizó su propia caché.

El pipeline que agotó el tiempo pasó por separado en 51,3 s. Se repitió la preparación desde el launcher y el controlador llegó a crear 3.047 de los 3.049 usados. Los dos pendientes se mantuvieron fuera de la lista de aciertos.

## Geometría de la piscina a 1080p nativo

La propuesta comunitaria de invismann identificó una causa de suelo ausente al dibujar mallas con comandos indirectos. El cambio local conserva el número de grupos del eje X y usa una sola fila y una sola capa para esta ruta de Series X. El despacho de cómputo tridimensional sigue usando sus tres dimensiones. Se probaron tanto la traducción directa como el procesamiento por lotes con D3D12 WARP. El ajuste puede guardarse en un perfil local desde **Ajustes → Pantalla y Calidad Gráfica → Recuperar terreno en mallas indirectas (Series X)**. [Propuesta original #996 de VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA/pull/996)

Se repitió el mismo guardado privado en la RTX 4090 con escena y salida a 1920×1080, escala 1 y generación de cuadros apagada. En el plano de las dos personas con sombrero se alinearon dos luces y ambos sombreros. Aparecieron las tumbonas, los parasoles y el suelo iluminado del recinto. En dos zonas de suelo de 80×40 píxeles se contaron los píxeles con los tres canales por debajo de 16. En cada zona la cuenta pasó de 3.200 a cero. La luminancia media subió de 9,84 a 215,36 en una y de 6,68 a 220,71 en la otra, en una escala de 0 a 255.

Los personajes conservaron contornos angulosos. La oficina mostró un resultado similar a su referencia anterior. En esta prueba faltó un encuadre equivalente de la carretera de Key Lento para acreditar la misma recuperación allí. La caché creció durante la primera pasada, por lo que esta comparación mide la diferencia de imagen. La cadencia se midió por separado en juego.

## Qué cuesta un cuadro en la lancha

En los cinco primeros tramos de navegación con HUD y movimiento se aislaron 26 ventanas completas. La mediana fue de 16,7 FPS, con mínimo de 5,9. En esas ventanas el cuadro costó 59,9 ms de mediana y la preparación 33,35 ms, con 9,65 ms para copias y 6,9 ms para texturas. Las copias de retorno en paralelo costaron 15,5 ms de mediana. Los contadores se solapan. En 35 lecturas del sensor la GPU mostró una mediana del 95 % de uso y 17.985 MiB de memoria ocupada en el equipo.

Al ampliar la lectura a ocho tramos, cinco muestras jugables por debajo de 10 FPS y once a 20 FPS o más permitieron comparar contadores del mismo segundo. En las lentas, la espera de mapeo al actualizar texturas fue de 65,1 ms de mediana y la GPU se quedó sin trabajo en cola durante 84,2 ms. En las rápidas fueron 7,4 y 1,5 ms, respectivamente. La copia de retorno cambió mucho menos, de 15,2 a 16,3 ms. La asociación señala dónde probar un cambio que conserve la resolución y los mipmaps.

El registro también informó de 688 comandos omitidos por cuadro de mediana y de una cola global de unos 670 pipelines. Son magnitudes distintas. Un mismo pipeline puede servir para muchos dibujos y la cola incluye trabajos anticipados. La sesión leyó una lista de 3.724 entradas para arranque anticipado y registró al menos 1.024 recreaciones con samplers estáticos. Dos shaders de cómputo Wave64 quedaron sin traducir. Con el detalle disponible no se puede asignar los dibujos omitidos a esos dos shaders.

La versión de diagnóstico de una pasada anterior de la lancha sí separó los motivos. En tres ventanas figuraron tanto constructores de trazado de rayos desactivados como shaders omitidos por el perfil. Para identificar el siguiente defecto visible hay que comparar el primer material perdido con su motivo de descarte en el mismo instante, conservando la cámara y el ajuste de terreno. Esa medición se puede hacer en un tramo corto, con los temporizadores de GPU desactivados para evitar alterar la prueba principal. [Contador de comandos](../crates/victory-gpu/src/draw.rs) · [Cola de pipelines](../crates/victory-gpu/src/pipeline/make.rs)

## Partida hasta el campamento

La pasada de 25 minutos alcanzó Sunrise RV Park y el objetivo de rescatar a Donnie. Se verificaron 8 min 35 s de juego efectivo. El tramo continuo más largo duró 1 min 56 s. La navegación requirió reintentos y se usó una vez la opción del juego para omitir un punto de control. Se excluyeron cinemáticas, fallos, menús y momentos de control incierto. Los 14 archivos de usuario comprobados y la configuración del launcher conservaron sus huellas al cerrar.

| Medida en las secciones jugables | Resultado con el perfil de terreno |
|---|---:|
| Ventanas de rendimiento completas | 84 |
| FPS nativos mínimo / mediana / máximo | 5,3 / 15,5 / 30,3 |
| Ventanas por debajo de 20 FPS | 73 de 84 |
| Ventanas a 30 FPS o más | 1 de 84 |
| Intervalos entre presentaciones DXGI | 7.652 |
| Percentil 95 / 99 entre presentaciones | 127,0 / 250,2 ms |
| Intervalos de más de 50 ms | 5.419 (70,8 %) |

En 37 muestras del campamento la cola de pipelines pendientes ya estaba vacía. Aun así se omitieron entre 913 y 1.176 comandos por cuadro, con mediana de 1.080. Por eso la precarga de estas escenas y la investigación de los materiales ausentes se miden por separado. La biblioteca que dejó la partida ocupó 278.831.000 bytes. Entre los pipelines registrados y reproducibles por la herramienta, la partida amplió el conjunto de precarga a 3.252.

La siguiente preparación ya usó el launcher instalado con el perfil **RTX 4090 · 1080p terreno**. Sus 90 variables efectivas coincidieron con la configuración del experimento que recuperó el suelo. El proceso aislado examinó 205 entradas en 54 s. El controlador aceptó 203 adicionales, quedaron dos incompatibles y ningún trabajador agotó el tiempo. El conjunto de pipelines cuya creación por el controlador quedó verificada pasó de 3.047 a 3.250.

La preparación terminó en 12 min 34 s, devolvió código 0 y creó el sello que comprueba el propio launcher al iniciar. En 99 s comprobó o recuperó 25.784 shaders de la caché y consignó 201 sin traducción. La fase de biblioteca volvió a crear los 3.250 pipelines verificados en 591,7 s, sin rechazos en esa fase. El archivo de biblioteca conservó exactamente su huella. El contador de creaciones incluye pipelines con samplers estáticos que el motor vuelve a crear en cada proceso para preservar el color.

## Juego con la precarga final

En la siguiente partida, el personaje navegó bajo el puente, llegó al muelle y avanzó a pie desde las rocas hasta un estacionamiento. En nueve observaciones del exterior se distinguieron las ondulaciones del agua, las juntas y el musgo en el muro, la textura de las rocas, la barandilla y las palmeras. En el estacionamiento se conservaron las líneas pintadas, las franjas diagonales de las columnas, el grano del hormigón al sol y detalles de la ropa. El asfalto perdió contraste en sombra profunda y la cara y vegetación se vieron menos nítidas durante el movimiento. Algunos bañistas de la introducción todavía mostraron materiales planos.

Los primeros 900 s acumulados de juego confirmado incluyeron navegación, aproximación al muelle y caminata. En 159 muestras de rendimiento, el mínimo, la mediana y el máximo fueron 6,0, 14,8 y 24,2 FPS nativos. En 149 muestras la cadencia cayó por debajo de 20 FPS. Los percentiles 95 y 99 de 13.384 intervalos entre presentaciones fueron 127,84 y 222,76 ms. Un 76,05 % superó los 50 ms por cuadro.

También se verificaron **15 minutos consecutivos** desde el estacionamiento hasta el muelle, con caminata y natación. Las 61 observaciones visuales y los 823 sondeos de control cubrieron el intervalo continuo de 1499,736 a 2399,736 s desde el arranque. En 172 muestras completas, los FPS nativos fueron **6,0 de mínimo, 14,65 de mediana y 22,3 de máximo**. Hubo 161 muestras por debajo de 20 y ninguna llegó a 30. De 13.398 intervalos entre presentaciones, el 79,39 % superó 50 ms. Los percentiles 95 y 99 fueron 117,70 y 161,05 ms. La partida cerró normalmente y los 14 archivos personales comprobados conservaron sus huellas.

### Dos minutos con el bloqueo corto de texturas

Se comparó el perfil de terreno con una segunda copia que activó únicamente `VICTORY_TEXTURE_SHORT_HOLD=1`. Las dos partidas comenzaron con el mismo guardado y cachés de 25.803 archivos de contenido idéntico. Se repitieron 120 s de timón y acelerador en la misma misión bajo el puente. Ambas empezaron con la lancha en agua abierta, con la boya a distinta distancia. A los 30 s una trayectoria estaba más cerca de un islote y a los 90 s el estado del objetivo también difería. Windows compartió su caché de controlador entre las dos pasadas.

| Medida | Perfil de terreno | Con bloqueo corto |
|---|---:|---:|
| FPS nativos de mediana | 12,90 | 12,05 |
| Muestras por debajo de 20 FPS | 19 de 21 | 22 de 22 |
| Espera acumulada de mapeo de texturas por cuadro, mediana | 37,10 ms | 45,55 ms |
| P95 / P99 entre presentaciones | 213,25 / 366,27 ms | 184,27 / 273,18 ms |
| Intervalos por encima de 50 ms | 67,33 % | 90 % |

Las dos rutas dieron resultados mixtos y atendieron a geometría distinta. Una observación de la segunda pasada mostró un rectángulo oscuro que cubría parte de la izquierda. La siguiente, 0,24 s después, mostró la zona despejada. Su origen queda sin determinar.

En la cinemática de la piscina se identificó el mismo plano por los dos sombreros y las parejas a ambos lados. Con el perfil habitual aparecieron la cubierta y las tumbonas. En la pasada con bloqueo corto faltaban ambas, los personajes tenían caras planas y los 2.432 píxeles de una zona de suelo de 76×32 estaban casi negros, frente a cero en el control. Ambos arranques confirmaron el ajuste de malla activo y la misma biblioteca. La pose y los trabajos de compilación pendientes diferían, y sólo hubo un arranque por variante. La imagen empeoró en esa pasada. Hace falta aislar su causa. El ajuste quedó desactivado en el perfil de juego. Se verificó el cierre y la integridad de los 14 archivos personales y del launcher en la segunda pasada.

## Verificación del launcher publicado

La rama con el ajuste de terreno por perfil pasó Clippy y ambas suites de GitHub Actions para Windows. Pasaron 1.227 pruebas en configuración normal y 1.281 con diagnóstico. Las pruebas incluyen perfiles anteriores, nombres personalizados y que la casilla afecte únicamente al motor local Series X. Se compiló el launcher en release y se conservó la misma compilación del motor para las comparaciones. [CI de la revisión 43b24d1](https://github.com/mc3yohan-lab/VIctory-RTX-Mc3yohan/actions/runs/46146751601)

## Nueva consulta de VIctory-NVIDIA y Neptune

Después de las pruebas con `v2026.11.28.01`, VIctory-NVIDIA publicó dos versiones. La .02 incorpora control por ratón y teclado. La .03 libera el cursor al abrir F1 y permite reasignar controles y ajustar la sensibilidad desde el menú. Sus notas no incluyen una medición nueva de imagen o FPS. En su propia RTX 5070 con Ryzen 7 9800X3D, el mantenedor documenta 26–30 FPS renderizados en las habitaciones iniciales, usando DLSS Calidad y salida 1440p. Para comparar con los 15 minutos de nuestra 4090 hay que igualar escena, resolución interna y generación de cuadros. [Release .03](https://github.com/trustno1-coder/VIctory-NVIDIA/releases/tag/v2026.11.28.03) · [Medición del mantenedor](https://github.com/trustno1-coder/VIctory-NVIDIA/blob/9ce3cf9e340adb1cc8de3a681e0f1b8016d46b3e/README.md)

Una de las fuentes públicas de Neptune es el port de zm0kie de la edición de Traffic e imgone. En el código del 26 de noviembre el autor reportó 4,6 → 8,4 FPS en un guardado con Ryzen 7 9800X3D y RTX 5070 Ti al cambiar cuándo se validan los argumentos de dibujo indirecto. Las notas de la edición del 25 de noviembre documentan 9–11 FPS en exteriores, con caídas durante la carga de recursos, y unos 12 en la casa. Usaron otra CPU y el modo Series S, a 720p internos con salida 1080p. [Port y medición](https://github.com/zm0kiemedia/Neptune_VI/blob/b900c6467c17b488dc448cf7f81ecb248f6b0573/README.md) · [Notas de la edición original](https://github.com/zm0kiemedia/Neptune_VI/blob/b900c6467c17b488dc448cf7f81ecb248f6b0573/docs/NEPTUNE-README.txt)

El árbol público de PossiblyPix, presentado como Project Neptune 1.0, incluye launcher y generación de cuadros. Su README reporta una mediana de 8,9 FPS y 6,1 en el décimo inferior durante pasadas de siete minutos con Ryzen 5 5600 y RTX 5070. La medición carece de resolución y estado de generación de cuadros. Ninguno de estos dos repositorios tenía una release publicada en GitHub al consultarlos. Tampoco se pudo vincular una afirmación pública de 24 FPS con un ejecutable identificable y una medición equivalente a nuestra ruta. [Árbol de código y resultados de Project Neptune](https://github.com/PossiblyPix/ProjectNeptune/blob/3f5b4d5abf3205e581c5ff47bd660ec9ee2df124/README.md)

El port de Neptune propone mantener la textura anterior mientras sube su sustituta para evitar destellos de cielo negro. El motor local ya hace esto para determinadas sustituciones con `VICTORY_KEEP_SHOWN`, cuyo valor predeterminado es 1. El candidato concreto para comparar es la validación de comandos indirectos después de la escritura en GPU. En nuestra rama hay que medir tanto los dibujos recuperados como los omitidos y el tiempo de cuadro antes de cambiar el comportamiento del perfil. [Descriptores en la rama probada](https://github.com/mc3yohan-lab/VIctory-RTX-Mc3yohan/blob/43b24d1272d181305750c621f9ae38fea3e5a579/crates/victory-gpu/src/descriptor/host.rs#L5382)

Hay un conflicto concreto en los comandos de malla. El filtro de Neptune lee X, Y y Z como dimensiones y pone a cero las tres si alguna supera 65.535. En los registros de Series X que sólo especifican X, el relleno de Y o Z puede superar ese límite. Aplicar ese filtro a estos registros descartaría trabajo válido que nuestra corrección de la piscina recupera. La parte que se puede probar por separado es la de `Draw` y `DrawIndexed` de un solo registro, manteniendo la invalidación si otra escritura modifica ese rango antes del siguiente dibujo. [Filtro de mallas de Neptune](https://github.com/zm0kiemedia/Neptune_VI/blob/b900c6467c17b488dc448cf7f81ecb248f6b0573/crates/victory-gpu/src/indirect.rs#L378-L386) · [Ruta de dibujos indirectos de Neptune](https://github.com/zm0kiemedia/Neptune_VI/blob/b900c6467c17b488dc448cf7f81ecb248f6b0573/crates/victory-gpu/src/draw.rs#L3640-L3670)

## Diagnóstico de un cuadro D3D12

Para validar el instrumental se usó una aplicación sintética de 256×160 que borra el fondo, dibuja un triángulo y presenta el cuadro. PIX 2611.19 capturó, reabrió e identificó `ClearRenderTargetView`, `DrawInstanced` y `Present`. RenderDoc 1.47 recuperó los dos shaders, los tres vértices y el color de dos píxeles del destino RGBA8. En el triángulo leyó (229, 56, 10, 255) y en el fondo (9, 31, 76, 255). Con ese procedimiento se puede seguir un dibujo de la piscina y contrastar los enlaces y la profundidad en el contorno del brazo. La verificación del instrumental y las mediciones de FPS se hicieron en procesos distintos.

### Dónde se pierde el detalle de los bañistas

En la RTX 4090 se reconoció el plano por los dos sombreros y se registraron los destinos intermedios del cuadro 3.821 con el diagnóstico del motor. El juego renderizaba a 1920×1080. Los recuentos de la tabla proceden de las imágenes de diagnóstico a 960×540. Se usaron los mismos rectángulos interiores para cada destino, sin incluir los bordes de los personajes.

| Zona | Píxeles | Colores en el destino de color base (#74) | Colores en la imagen HDR visualizada (#125) |
|---|---:|---|---:|
| Espalda izquierda | 6.804 | 1, RGB (178, 134, 121) | 355 |
| Espalda derecha | 5.832 | 1, RGB (174, 128, 110) | 258 |
| Vegetación cercana | 570 | 321 | 518 |
| Franja oscura de la terraza | 4.074 | 1, negro | 11 |

El color de ambas espaldas ya era uniforme antes del ajuste final de brillo. El contorno anguloso también aparecía en el destino de profundidad (#34). En la franja de terraza había 22 niveles de profundidad y llegaba algo de iluminación a la salida. Por tanto, un suelo oscuro en la imagen final también puede tener geometría presente. Estos datos pertenecen a este plano.

Entre los dibujos que escribieron en #74 se identificaron 44 operaciones de transformación de mallas con animación de piel. La variante de fragmento usada por 30 de ellas carece de lecturas de imagen tanto en el programa original como en su traducción. Las otras dos variantes sí leen imágenes. Las 44 usan el mismo encuadre y recorte. Hasta atribuir el píxel del hombro a un dibujo concreto, estos tres grupos siguen siendo candidatos. Las capturas y los datos del juego se analizaron en almacenamiento local.

El registro de operaciones de ese cuadro identificó el motivo de 251 descartes. Hubo 212 de resolución de trazado de rayos, 32 de luces locales por marcha de rayos y seis del constructor de estructuras de rayos. Esas rutas estaban desactivadas en el perfil. El descarte restante fue la traducción de un programa de cómputo de efectos. El contador de operaciones descartadas, por sí solo, sobrestimaría cuántas traducciones fallaron.

### Qué pudieron capturar PIX y RenderDoc

RenderDoc se conectó al proceso del juego y se solicitó un cuadro de la piscina. Windows agotó la memoria comprometida al reservar otros 4 MiB durante la captura y quedó sin escribirse el archivo RDC. En la prueba con el nuevo disparador de PIX, el capturador se armó antes de crear D3D12. La ventana se quedó en el menú mientras seguía la creación de pipelines y se cerró a los ocho minutos. Las medidas de color y profundidad anteriores proceden del diagnóstico interno del motor.

El disparador de PIX se probó aparte con el módulo Rust del motor y un triángulo sintético. Al cuarto cuadro se solicitó una captura. PIX abrió el archivo de 328.939 bytes y exportó el borrado del destino, `DrawInstanced(3, 1, 0, 0)` y la presentación. El coste de instrumentación queda fuera de las mediciones de FPS.

### Recuperación de la biblioteca nativa de pipelines

Una sesión instrumentada de PIX rechazó la biblioteca del controlador y guardó 848 bytes en su lugar. La última partida nativa había guardado 279.977.728 bytes. Tras cerrar el proceso instrumentado se restauró la copia nativa anterior de 278.831.000 bytes y se verificó su huella. La siguiente partida aceptó una copia idéntica de esa biblioteca. En el cuadro 2.749 se distinguían el suelo, la vegetación y el edificio, y los dos personajes seguían mostrando piel lisa y contornos angulosos.

El motor detecta ahora los módulos de captura de PIX y RenderDoc después de crear el dispositivo D3D12. Cuando encuentra uno, crea directamente los pipelines del dispositivo instrumentado. Una prueba con dos archivos independientes verifica que el perfilador conserva tanto la biblioteca nativa como un reemplazo pendiente para el siguiente arranque. Las siguientes pruebas de juego usan además copias privadas de toda la caché.

## Precarga de contenedores incrustados

El escáner aceptaba la longitud declarada de cada contenedor DXBC pero entregaba al cálculo de la clave todos los bytes desde el comienzo del contenedor hasta el final del archivo. En una prueba sintética, el mismo shader apareció tres veces, solo y en dos posiciones de otro archivo. El ejecutable anterior calculó tres claves distintas. La corrección usa el tramo que validó el lector DXBC y la prueba exige los mismos bytes en las tres posiciones.

En el ejecutable de la instalación de prueba se encontraron diez contenedores válidos que sumaban 9.548 bytes. Antes entraban además 105.462.236 bytes ajenos a esos contenedores en los cálculos de claves. El cambio afecta a la identificación y precarga de shaders incrustados. Los materiales de los bañistas tienen una prueba visual independiente.

Se descomprimieron en memoria los 26.503 registros reconocidos del archivo de shaders. Todos se pudieron leer. En la pasada de la piscina, las huellas de los dos shaders que el motor rechazó coincidieron con programas de cómputo de efectos para recopilar triángulos y reubicar memoria. El fallo fue la traducción de Wave64 al ancho de 32 carriles de la GPU. Los pases de iluminación estándar y de piel ya tenían pipeline disponible en su primer uso. Estos datos localizan dos rechazos reales y dejan pendiente identificar el dibujo que dio al hombro su contorno. Otro fork consiguió que el programa de reubicación pasara la validación DXIL en una RTX 5070. [Prueba del otro fork](https://github.com/DoubleGhosty/cool_fox/issues/3)

## Repetición de la partida desde el launcher

El launcher admite `--play-current-profile` para ejecutar el mismo perfil guardado, entorno y motor que usa el botón **Jugar**. El proceso espera al cierre del juego y devuelve un error si el motor falla. El registro identifica el perfil por nombre cuando coincide con los ajustes en vigor. En la prueba con un motor sintético se verificaron Series X, salida 1920×1080, escala 1, espera de texturas y mallas indirectas de una dimensión. Un hijo que terminó correctamente produjo salida 0 del launcher y uno que devolvió 19 produjo salida 1 y dejó el 19 en el registro.

### Piscina en el motor normal a 1080p

Se reprodujeron la piel, el cabello, la tela y la iluminación de la terraza con el motor local en dos ejecuciones independientes. Una usó la compilación optimizada de diagnóstico. La otra arrancó mediante el launcher de escritorio con el perfil **RTX 4090 · 1080p terreno**, generación de cuadros apagada y el cambio de Neptune desactivado. En dos parejas de imágenes alineadas, la correlación dentro del recorte de los personajes fue 0,969 en ambos casos. A una escala común de 480×244, el borde superior del sombrero difería en un píxel de mediana en ambas parejas. Una muestra del suelo iluminado dio RGB (239, 223, 196) en el launcher y (238, 220, 193) en el diagnóstico.

La captura de la ventana ya mostraba detalle antes del disparo de diagnóstico. La sonda comparó dos destinos de color en ocho coordenadas durante cuatro cuadros. Se ejecutaron 180 dibujos de seis variantes de shader seleccionadas. Las dos escrituras que cambiaron el color correspondían al fondo y al borde de un brazo. El interior de los torsos quedó sin un dibujo atribuible con ese filtro. En un arranque previo se había cargado la misma biblioteca de 278.831.000 bytes y se veía suelo iluminado con personajes más lisos. Cambiaron el número de traducciones disponibles y la compilación del motor. No se ha aislado la causa de todos los defectos de piel.

En el registro del cuadro defectuoso había 12 operaciones de deformación de personajes de bajo detalle. En los dos cuadros detallados analizados había 12 de deformación completa y dos de bajo detalle por cuadro. En uno se registraron 205 dibujos de personajes texturizados y 216 de pelo. Esas dos familias no aparecían en el registro del cuadro defectuoso. Los registros tienen distinta cobertura y el historial de píxel sólo incluyó seis variantes. En los cuatro arranques, el título ya había enlazado un shader de personajes texturizados entre 123 y 127 s antes de la toma. Importa identificar qué geometría pidió para los bañistas en ese instante y qué recibió la GPU.

El registro de la partida con personajes angulosos confirma que el controlador ya había creado pipelines con 13 de las 14 parejas de shaders de malla y píxel de los dos cuadros detallados. La creación ocurrió entre 86 y 126 segundos antes de la toma defectuosa. Esas 13 parejas cubren 368 de 369 envíos identificados en los dos cuadros buenos. El estado completo del pipeline puede variar aunque coincida la pareja, y aún falta atribuir el torso a un envío concreto. Estos resultados dan prioridad a comprobar la selección de malla, nivel de detalle y datos de entrada en el momento del dibujo.

Se tradujeron por separado los 24 shaders de cómputo con accesos de 16 bits de los cuadros detallados. Los 425 accesos tienen información de tipo en las tablas del motor local. La ruta estática que modifica VIctory-NVIDIA `.03` para tablas sin esa información no interviene en esos accesos. [Versión comparada de VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA/releases/tag/v2026.11.28.03)

En el fotograma degradado, 14.072 descriptores de texturas estaban pendientes de revisión. El más antiguo se había escrito 1.122 presentaciones antes. En la partida detallada del launcher había 1.645 pendientes y el más antiguo tenía 164 presentaciones. El tiempo desde el primer enlace del shader de personaje hasta el plano fue parecido, pero durante ese tiempo el motor sólo presentó 342 cuadros en la captura degradada y 1.254 en la detallada de diagnóstico. Queda por identificar qué recursos de esos descriptores intervienen en el dibujo de los dos personajes. La prueba sintética D3D12 WARP conservó los 128 patrones de 16 bits enviados, incluidos índices 0xFFFF, NaN y subnormales. [Prueba local de vistas de 16 bits](../crates/victory-shader/src/emit/valu_tests.rs)

### Qué preparó el launcher

La repetición real con **Preparar gráficos** tardó 6 min 35 s. Se registraron 25.784 shaders en caché y 201 entradas sin traducir. De las 85 descripciones nuevas que se intentaron, 83 produjeron un pipeline y dos de cómputo siguieron pendientes. La última fase reconstruyó 3.333 pipelines ya verificados en 283,7 s. La biblioteca resultante ocupó 279.813.990 bytes y la partida posterior la cargó correctamente. La configuración del perfil conservó su huella.

El catálogo local contenía 83.559 descripciones. De las 4.098 claves del historial de uso, 3.335 tenían una descripción y 763 carecían de ella. De estas últimas, 490 también aparecían en un catálogo privado anterior de VIctory-NVIDIA. Una clave puede proceder de otra versión del motor. El juego local permite registrar su propia descripción cuando vuelve a solicitarla. El modo `VICTORY_PIPELINE_BOOK=used` guarda las que pide cada dibujo o despacho, incluidas las variantes creadas para un formato de destino distinto. El modo `1` conserva el catálogo completo. La precarga informa de su cobertura y el launcher vuelve a indicar preparación pendiente cuando crece el catálogo.

### Prueba del cambio de dibujos indirectos de Neptune

Se compararon dos arranques del mismo ejecutable desde el launcher, con el perfil de Series X a 1080p nativos, FG apagado y copias iniciales idénticas de la partida y 25.892 archivos de caché. La única opción experimental que se varió fue la agrupación de un único `Draw` o `DrawIndexed` indirecto. Se mantuvo el tratamiento local de las mallas que usan una dimensión. [Implementación de referencia de Neptune](https://github.com/zm0kiemedia/Neptune_VI/blob/b900c6467c17b488dc448cf7f81ecb248f6b0573/crates/victory-gpu/src/draw.rs#L3640-L3670)

Con la opción apagada, la piedra de la terraza, el pelo y el relieve de la piel eran visibles. Con la opción encendida, reaparecieron los personajes angulosos y una franja de terraza muy oscura. En los recortes de la ventana, a 240×135, el color mediano de esa franja fue RGB (239, 224, 199) y (8, 7, 9), respectivamente. Las cámaras tienen posiciones algo diferentes. El segundo arranque sólo conservó el plano de la piscina a resolución reducida. Los dos ya habían creado pipelines D3D12 para las 14 parejas de shaders de los personajes detallados. Cerca de la toma, el segundo tenía 286 descriptores pendientes de revisión frente a 1.645 en el primero. El defecto se reprodujo también con una cola corta. En una pasada por variante quedan sin separar el efecto del cambio y las variaciones de streaming entre arranques. El cambio experimental quedó fuera del motor distribuido.

Durante el tramo común de **40,368 segundos de control de la lancha**, las dos pasadas registraron todas las ventanas de FPS por debajo de 20. La generación de cuadros estaba apagada.

| Métrica del tramo común | Opción apagada | Opción encendida |
|---|---:|---:|
| FPS nativos mínimos por ventana | 6,9 | 5,0 |
| FPS nativos de mediana | 10,65 | 11,7 |
| Intervalo entre presentaciones, p95 | 203,5 ms | 264,9 ms |
| Intervalo entre presentaciones, p99 | 315,5 ms | 578,8 ms |
| Intervalos de más de 50 ms | 74,0 % | 94,0 % |

El control sin el cambio acumuló 117,894 segundos de juego verificable, con una mediana de 11,0 FPS en todo ese tramo. En la variante experimental desapareció el HUD y el piloto dejó de enviar entradas al segundo 43,73. La evidencia guardada no permite atribuir la desaparición a un fallo de misión. Ambos procesos terminaron con código 0 y las huellas de los archivos personales coincidieron antes y después.

### VIctory-NVIDIA .03 y VIctory-NVIDIA-Lite

En esta RTX 4090, la versión `v2026.11.28.03` arrancó mediante el launcher y pasó por la piscina con Series X, escena a 1920×1080, salida a 2560×1440 y FG y DLSS apagados. Se veían las losas, el pelo y el relieve de la piel. El contador marcaba **9,5 FPS** en un cuadro de ese plano. La pasada duró 390 s. La ventana se cerró y el informe todavía enumeraba el PID del juego. Se verificó más tarde que el PID ya no existía. Esta pasada prueba el arranque y la imagen en esa escena. La estabilidad a 30 FPS durante 15 minutos sigue pendiente. [Versión probada](https://github.com/trustno1-coder/VIctory-NVIDIA/releases/tag/v2026.11.28.03)

Antes de jugar, el trabajo de shaders de la versión .03 terminó con 25.760 entradas en caché y 225 sin traducir. De los 83.569 pipelines enumerados, 2.842 habían quedado registrados como completados cuando se pausó la precarga. El ritmo de los primeros 2.000 fue de 99 s y la proyección superaba una hora para un catálogo completo. Se reanudó el juego con esa preparación parcial. El siguiente arranque de precarga puede continuar desde los registros del mismo ejecutable y controlador.

VIctory-NVIDIA-Lite, de Dipuuu111, apunta a equipos con **8 GB de VRAM y 16 GB de RAM**. Reduce reservas y revisiones de texturas, con cambios que pueden influir en la llegada tardía de materiales. Su README parte de aproximadamente 10–12 FPS nativos en portátiles RTX de 8 GB y presenta 20–30 FPS como objetivo. El ejemplo del fork usa Series S. Su comando `play --res 1080to1440` permite igualar la escena y salida de la prueba .03. La revisión fijó el código en `7921fa7`. La página de releases del proyecto estaba vacía. [Código revisado](https://github.com/Dipuuu111/VIctory-NVIDIA-Lite/commit/7921fa75509ed421b810985ac310306f81067d88) · [Objetivo de Lite](https://github.com/Dipuuu111/VIctory-NVIDIA-Lite#roadmap-in-progress)

Se compiló Lite desde ese código y se precargaron 25.760 shaders y 2.235 pipelines que la partida había usado. En la RTX 4090, el arranque normal se cerró a los 15,84 s por `E_INVALIDARG` al grabar una lista de comandos D3D12. La repetición con las subidas previas de textura desactivadas se cerró a los 16,0 s con el mismo HRESULT al cerrar una lista. En los dos intentos se usaron Series X, escena a 1920×1080, salida a 2560×1440 y FG y DLSS apagados. Lite quedó descartado para esta configuración. Se eligió el perfil de VIctory-NVIDIA oficial .03 que llegó a la piscina con el suelo y los materiales visibles.
