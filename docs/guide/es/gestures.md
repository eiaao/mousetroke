---
title: "Gestos de ratón"
description: "Graba trazados y formas con el ratón, combina botones, rueda y teclas, y ajusta el reconocimiento de gestos."
order: 3
---

# Gestos de ratón

**Linux** — Mantén pulsada Ctrl, Mayús o Alt antes de pulsar el botón derecho, central o lateral. Suelta la tecla tras el gesto para enviar atajos. El botón izquierdo se puede combinar con otros botones o con la rueda, pero no con teclas del teclado.

## Grabar un trazo direccional

Abre **Todas las aplicaciones → Gestos de ratón → Nuevo gesto**. Ponle nombre y elige **Cómo empieza**: **Mantener pulsado el botón derecho**, **Mantener pulsado el botón central**, **Mantener pulsado el botón lateral 1** o **Mantener pulsado el botón lateral 2**. Los botones laterales corresponden a X1 y X2.

En el área de dibujo, mantén pulsado el botón izquierdo o derecho, dibuja y suelta. El lienzo de grabación acepta cualquiera de los dos botones con independencia del disparador que hayas elegido. Los segmentos rectos se convierten en un trazo direccional, como `←` o `↓→`; vuelve a dibujar para sustituirlo. Haz clic en **Elegir acción**, busca o explora la [biblioteca de acciones](action-library.md), selecciona una acción predefinida y rellena los parámetros necesarios. Graba un atajo propio con **Enviar un atajo…**, arriba del selector, y usa **Avanzadas** para comandos, Lua o menús; consulta [Acciones](actions.md). Prueba después el gesto fuera de la configuración con su botón disparador real.

## Grabar una forma

Las curvas como C, O o S son gestos de forma. La grabadora detecta automáticamente si es un trazo o una forma. Si es necesario, haz clic en **Usar como forma** o **Usar como trazado** después de dibujar, o elige **+ Añadir un paso → Dibujar una forma**.

Dibuja la misma forma 2–3 veces, manteniendo el mismo punto de inicio y la misma dirección. Suelta después de cada muestra. Se necesita al menos una muestra válida para guardar; la grabadora conserva hasta cinco muestras y puede eliminar muestras individuales. Atiende a sus mensajes de coherencia y de conflicto. Los gestos de forma se ejecutan al soltar el botón disparador.

## Añadir botones, rueda o teclas

En **Después**, haz clic en **+ Añadir un paso**. Puedes añadir **Dibujar un trazado**, **Dibujar una forma**, un botón del ratón en **Hacer clic con un botón del ratón**, **Arriba** / **Abajo** en **Girar la rueda**, o **Mantener una tecla**. La última opción graba la tecla que pulses.

Por ejemplo, empieza con el botón derecho y añade un clic izquierdo, o añade rueda hacia arriba para ejecutar una acción de volumen repetidamente mientras mantienes el disparador. Los pasos están ordenados: ejecútalos en el orden mostrado conservando el botón disparador. Quita un paso con su botón ×.
En **Mantener modificadores**, marca Ctrl, Mayús o Alt (y ⌘ en Mac) para usarlos junto con el botón de activación. En Linux, mantén pulsados primero los modificadores. En Windows y macOS también puedes pulsarlos después del botón de activación; un modificador más un clic simple del botón de activación también funciona (por ejemplo, **Mayús + botón derecho**). Las teclas modificadoras izquierda y derecha cuentan como la misma tecla. En la lista de gestos, estos gestos se describen empezando por el modificador y muestran una pequeña insignia en el icono. Si ningún gesto usa el modificador que mantienes, los gestos sin él se reconocen como de costumbre.


### Mantener botón izquierdo + teclas o botones del ratón

Cuando **Cómo empieza** es **Mantener pulsado el botón izquierdo**, puedes añadir teclas del teclado o los botones derecho, central o laterales desde **Hacer clic con un botón del ratón**: un paso (como `B`) o una secuencia (como `E` y luego `W`, o `1` dos veces). Mantén pulsado el botón izquierdo, pulsa las teclas y suelta el botón para ejecutar la acción. Al pulsar una tecla que continúa un gesto, un aviso en la parte inferior de la pantalla muestra las teclas pulsadas hasta ahora, o el nombre del gesto cuando solo queda uno y ya se pulsaron todas sus teclas. Si después pulsas una tecla que no continúa ningún gesto, este intento se cancela y soltar el botón izquierdo no hace nada. El clic izquierdo normal, el arrastre y la selección de texto no se ven afectados: mientras el botón izquierdo está pulsado, solo se interceptan las teclas que continúan un gesto, y Ctrl, Mayús, Alt y Win nunca. Si no pulsas la primera tecla del teclado en los 3 segundos siguientes a pulsar el botón izquierdo, no se intercepta ninguna tecla del teclado durante esa pulsación (los botones del ratón no se ven afectados por este límite). Es útil para dejar la mano izquierda en el teclado, por ejemplo: arrastrar para seleccionar texto, seguir manteniendo pulsado el botón izquierdo, pulsar `B` y soltar el botón para buscar la selección con Bing. También puedes usar solo el ratón: asigna **Mantener pulsado el botón izquierdo + hacer clic con el botón derecho** a «Copiar», arrastra para seleccionar texto, sigue manteniendo pulsado el botón izquierdo, haz clic con el botón derecho y suelta; se copia la selección y no aparece el menú contextual.

Si pulsas teclas o haces clic con botones del ratón sin mover el ratón después de pulsar el botón izquierdo, la aplicación recibe un clic izquierdo al soltar, así que mantener pulsado sobre un enlace o un botón lo activa. Para acciones sin relación con la selección, como cerrar una pestaña o ir al principio, encaja mejor **Mantener pulsado el botón derecho + hacer clic con el botón izquierdo**: ese clic izquierdo nunca se entrega a la aplicación.

Al soltar el botón izquierdo, Mousetroke entrega primero la liberación a la aplicación y luego ejecuta la acción, así que acciones como seleccionar todo o cambiar el nombre no se deshacen con ese clic. Las acciones que usan el texto seleccionado (como buscar o traducir la selección, o una URL o un comando con `%MS_SELECTED_TEXT%`) leen el texto antes de soltar, y una acción que solo copia o corta (Ctrl+C o Ctrl+X en Windows, ⌘C o ⌘X en Mac) también se ejecuta antes de soltar. Si la acción es un script Lua, un menú o una copia junto con otras teclas, mantener pulsado sin moverte sobre un texto ya seleccionado puede perder la selección; usa en su lugar una de las acciones anteriores.

También puedes añadir un único paso de rueda (Arriba o Abajo en **Girar la rueda**), para usos como subir o bajar el volumen manteniendo pulsado el botón izquierdo: pulsa el botón izquierdo, no muevas el ratón y gira la rueda; la acción se ejecuta en cada paso, tantas veces como gires. Si te has movido después de pulsar (por ejemplo, al desplazarte mientras seleccionas texto) o algún paso de la rueda ya llegó a la aplicación durante esta pulsación, la rueda llega a la aplicación como siempre. La rueda debe ser el único paso y no se puede combinar con teclas. La aplicación sigue recibiendo la pulsación y la liberación del botón izquierdo, así que al soltarlo se hace clic donde pulsaste; lo más seguro es mantenerlo sobre una zona vacía o el escritorio.

En los gestos direccionales, **Ejecutar en cuanto se reconozca** los ejecuta sin esperar a que sueltes. Los gestos con la rueda ya se ejecutan en cada paso y no lo necesitan. Las formas esperan siempre a que sueltes. **No mostrar el nombre del gesto al dibujar** oculta el nombre de esa asignación.

## Reconocimiento y aspecto

En **Preferencias → Reconocimiento**:

| Ajuste | Efecto |
|---|---|
| Tiempo de espera antes de tratarlo como clic | Predeterminado: 500 ms; control deslizante de 150–1500 ms. Mantén el botón sin moverte durante este tiempo para que pase como clic/arrastre normal. |
| Pausa a mitad del gesto antes de cancelarlo | Predeterminado: 10 s; control deslizante de 1–10 s. Cuando aparece el rastro, quedarse quieto durante ese tiempo cancela el gesto, igual que pulsar Esc mientras dibujas: no se ejecuta ninguna acción ni aparece el menú contextual al soltar. Mover el ratón, girar la rueda o pulsar otro botón o tecla reinicia el tiempo; un ligero temblor no cuenta como movimiento. No se cancelan las pulsaciones largas de los botones laterales ni las pulsaciones en las que ya se ejecutó una acción con la rueda. |
| Sensibilidad del trazado | Predeterminado: 30 px; control deslizante de 10–80 px. Los valores más pequeños reconocen trazos más cortos, pero facilitan los gestos accidentales. |

En **Aspecto** hay **Tema de la interfaz** (Sistema, Claro u Oscuro; se aplica de inmediato a la ventana de ajustes). **Respuesta al dibujar** es una vista previa en vivo con tres pestañas arriba: **Rastro**, **Flechas de dirección** y **Nombre del gesto**; la barra de abajo contiene el interruptor y las opciones de la pestaña actual. Los tres interruptores son independientes. Por ejemplo, si desactivas solo las flechas, al dibujar ves únicamente el rastro y el nombre aparece cuando el gesto coincide; **Nombre del gesto** también controla el aviso **No reconocido** cuando nada coincide. Los números se cambian con − y + o escribiéndolos. El rastro tiene grosor, color, opacidad, **Resplandor** (no en Mac, activado por defecto; al desactivarlo queda una línea lisa del grosor elegido), **Desvanecer al terminar** y **Gris hasta reconocerse** (desactivado por defecto; al activarlo, el rastro es gris mientras no coincide con ningún gesto). Con **Nombre del gesto** activado, al soltar el rastro desaparece al instante, sin desvanecerse. Las flechas y el nombre del gesto comparten tamaño (16–96 px, 24 px por defecto; se puede aumentar en pantallas de alta resolución), color y opacidad. El tiempo visible (0,3–3 s, 0,6 s por defecto: cuánto permanecen el nombre del gesto y el aviso «no reconocido» tras un gesto) se ajusta en la pestaña **Nombre del gesto**. El rastro y el texto tienen cada uno un color y una opacidad; salvo que actives **Gris hasta reconocerse**, no cambian de color cuando se reconoce un gesto. El rastro también puede cambiar de color a lo largo del recorrido: elige **Arcoíris** o **Dos colores** en su lista de colores y los colores se repiten según la distancia trazada; elige un color normal para volver a uno solo. Al final está **Lanzar una bomba al garabatear (sorpresa)**, activada por defecto: cuando un gesto se alarga demasiado y se cancela, cae una bomba en el cursor, como máximo una vez cada 30 segundos y nunca en aplicaciones a pantalla completa. Aquí no hay un control deslizante para el umbral de reconocimiento de formas.

## Buscar, copiar y desactivar

Pulsa **Ctrl+F** en Windows o **⌘+F** en Mac para buscar en la lista actual por nombre, trazado o acción. Usa **Gestos de ratón** / **Bordes de pantalla** y los filtros de botón/posición; **Desactivado** muestra las entradas desactivadas.

Con **Ordenar**, arriba a la derecha de la lista, puedes ver los gestos en orden manual, primero los añadidos recientemente, por nombre, por trazo o primero los más usados. Solo el orden manual cambia el orden en la configuración: arrastra un gesto para moverlo, o selecciónalo y pulsa Alt+↑/↓ (⌥+↑/↓ en Mac); el cambio se puede deshacer. Mientras haya una búsqueda no se puede reordenar; bórrala primero. Las demás opciones solo cambian lo que ves, y al ordenar por trazo quedan juntos los gestos que empiezan igual. Los usos salen de las estadísticas de este equipo. La elección se recuerda en este equipo para todas las aplicaciones.

Un solo clic solo selecciona un gesto de la lista. Haz doble clic, pulsa Intro o pulsa el botón ✎ a la derecha de la fila para abrir el editor. Con el editor abierto, al hacer clic en otro gesto pasas a ese. A la derecha de cada fila se muestra lo que hace realmente la acción, como el dominio del sitio web, el motor de búsqueda o el nombre de la carpeta; pasa el ratón por encima para ver el valor completo. La búsqueda también coincide con este texto.

Haz clic derecho en un gesto de la lista y elige **Duplicar**, o selecciónalo y pulsa Ctrl+D / ⌘+D. **Copiar a / Mover a…** del menú contextual coloca un gesto en otras aplicaciones; consulta [reglas por aplicación](per-app.md). Dale a la copia un trazado distinto: los dibujos idénticos en un mismo ámbito entran en conflicto, así que no te fíes del orden de la lista para elegir una acción. Usa el conmutador **Activado** / **Desactivado** del editor, o Espacio sobre una fila seleccionada de la lista, para desactivarlo sin borrarlo. Las asignaciones desactivadas dejan por sí solas de reservar su disparador. **Cambiar nombre** en el menú contextual, o F2 sobre un gesto seleccionado, le cambia el nombre en la propia lista.

Siguiente: [biblioteca de gestos](gesture-library.md), [bordes de pantalla](screen-edges.md), [reglas por aplicación](per-app.md), [sintaxis de envío de teclas](key-sequences.md).
