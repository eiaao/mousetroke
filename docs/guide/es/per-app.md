---
title: "Reglas por aplicación"
description: "Añade aplicaciones, personaliza gestos, excluye aplicaciones y configura la pausa a pantalla completa con excepciones por aplicación."
order: 6
---

# Reglas por aplicación

## Añadir una aplicación

Haz clic en **Agregar aplicación…** en la barra lateral. Elige **Definir gestos específicos** o **Desactivar gestos en ella** y, a continuación:

- Selecciona una entrada en **En ejecución**.
- Haz clic en **Elegir una ventana** y luego haz clic en la ventana de la aplicación; Esc o el clic derecho cancelan.
- Usa **Examinar…** para elegir la aplicación.
- Suelta una aplicación o su acceso directo en la ventana de configuración. Mac admite bundles `.app` y archivos ejecutables; sus ámbitos usan ID de bundle cuando están disponibles.

Las reglas de Windows pueden coincidir con un nombre de ejecutable o una ruta completa, sin distinguir mayúsculas de minúsculas. Las identidades de aplicaciones de Mac suelen tener el aspecto de `com.apple.Safari`. Usa el selector en lugar de adivinar la identidad. El ámbito de la aplicación aparece en la barra lateral y puede tener sus propios gestos de ratón y bordes de pantalla.

## Gestos específicos y globales

**Todas las aplicaciones** contiene los gestos globales. Un gesto específico de una aplicación tiene prioridad sobre el gesto global correspondiente. Con **Usar también los gestos globales** activado, las asignaciones globales siguen disponibles cuando las de la aplicación no coinciden. Desactívalo para usar solo los gestos de esa aplicación.

Por ejemplo, añade un navegador, crea un gesto de botón derecho `↓→` y asigna allí una acción distinta. Las demás aplicaciones conservan la acción global de `↓→`. Para copiar una configuración existente, usa [Duplicar](gestures.md#buscar-copiar-y-desactivar) dentro de su ámbito y edita la asignación. Para grabar un trazo una sola vez y darle una acción distinta en cada aplicación, usa la [biblioteca de gestos](gesture-library.md).

El editor de gestos muestra dónde se guarda la asignación. Haz clic derecho en el gesto de la lista y elige **Copiar a / Mover a…**, selecciona las aplicaciones de destino y haz clic en **Copiar** o **Mover**. Puedes elegir varias aplicaciones ya añadidas a la vez o añadir una aplicación desde el cuadro de diálogo. Las copias tienen ajustes independientes; al mover, la asignación se elimina de su ámbito original. Si un destino ya tiene el mismo dibujo, elige si omitirlo o reemplazarlo. Toda la operación se puede deshacer desde el aviso. Una asignación copiada a una aplicación con los gestos desactivados se conserva, pero no se ejecutará hasta que se activen los gestos en ella.

## Escritorio (Windows)

**Escritorio** en la barra lateral reúne los gestos dibujados en una zona vacía del escritorio. Funciona como el ámbito de una aplicación: puedes darle sus propios gestos, elegir **Usar también los gestos globales** o desactivar **Usar gestos**. De forma predeterminada usa los gestos globales y los bordes de pantalla, además de dos gestos de escritorio: el dibujo de **Nueva pestaña** crea una carpeta nueva, y mantener pulsado el botón derecho mientras se hace clic con el botón izquierdo cambia el nombre del icono seleccionado. Estos dos activan el escritorio antes de enviar las teclas.

En el escritorio se omiten cerrar, minimizar, maximizar o fijar una ventana, salir de una aplicación y forzar su cierre, para que no puedan abrir el cuadro de apagado ni cerrar el Explorador de archivos.

Los ajustes procedentes de una versión anterior no incluyen **Escritorio**, ni tampoco aquellos en los que lo quitaste: elige **Escritorio** en la parte superior de la lista **Agregar aplicación…**, o usa **Elegir una ventana** y haz clic en el escritorio. Al añadirlo se incorporan los dos gestos integrados. Con **Usar también los gestos globales** desactivado, los bordes de pantalla globales heredados dejan de responder en el escritorio; los bordes de pantalla definidos en **Escritorio** siguen funcionando. Mac aún no distingue el escritorio; los gestos dibujados allí se aplican a la aplicación en primer plano.

## Desactivar los gestos en una aplicación

Selecciona la aplicación en la barra lateral y desactiva **Usar gestos**. Esto desactiva sus propios gestos, los gestos globales y los disparadores de borde. Los botones derecho, central y laterales pasan con normalidad. Las asignaciones guardadas se conservan; al volver a activar **Usar gestos** se restauran. El botón de papelera **Quitar esta aplicación**, arriba a la derecha de la página de la aplicación, elimina el ámbito específico de la aplicación.

Esto es útil para el escritorio remoto, las máquinas virtuales, el modelado 3D, las herramientas de diseño y los editores de juegos que usan el arrastre con el botón derecho o central. La lista **Se sugiere desactivarlos** del selector incluye aplicaciones conocidas de estas categorías. Las aplicaciones instaladas detectadas se pueden añadir en grupo.

## Pantalla completa y primera ejecución

La pausa automática a pantalla completa está activada de forma predeterminada: el motor evita iniciar gestos y disparadores de borde mientras la aplicación en primer plano se detecta a pantalla completa. Cubre los juegos, el vídeo y las presentaciones a pantalla completa; es independiente del estado de pausa manual. En Windows, la detección comprueba una ventana sin bordes que cubra su monitor y excluye las ventanas del escritorio o del shell. Mac compara la ventana de la aplicación en primer plano con los límites de la pantalla. Por eso, una aplicación con aspecto de pantalla completa puede comportarse de forma distinta en las dos plataformas.

Desactiva “Pausar gestos en pantalla completa” en Preferencias para cambiar el ajuste global. En “En pantalla completa”, cada aplicación ofrece “Seguir ajuste global”, “Mantener activos” y “Pausar gestos”; la elección explícita de la aplicación tiene prioridad. Para usar gestos globales en Chrome a pantalla completa, añade Chrome, conserva la herencia de gestos globales y elige “Mantener activos”. No hace falta añadir gestos propios. La pausa manual y las exclusiones siguen vigentes.

Para un juego en ventana o un escritorio remoto, añade una exclusión explícita. Para pausar en todas partes, usa el [comando de la bandeja o de la barra de menús, o el atajo de pausa](getting-started.md#pausa).

La guía de primera ejecución muestra las aplicaciones detectadas que suelen necesitar su propio arrastre con el ratón. Las entradas marcadas quedan desactivadas al terminar. Revísalas antes de continuar. La configuración integrada de Mac también incluye ámbitos desactivados para sus aplicaciones de exclusión sugeridas; estos no tienen asignaciones específicas. Puedes cambiar las exclusiones más tarde desde la barra lateral.

Siguiente: [biblioteca de gestos](gesture-library.md), [acciones](actions.md), [copia de seguridad de la configuración](config.md), [solución de problemas](troubleshooting.md).
