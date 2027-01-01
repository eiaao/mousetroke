---
title: "Gestos de mouse"
description: "Grave traçados e formas de mouse, combine botões, roda e teclas do teclado, e ajuste o reconhecimento de gestos."
order: 3
---

# Gestos de mouse

**Linux** — Segure Ctrl, Shift ou Alt antes de pressionar o botão direito, central ou lateral. Solte a tecla após o gesto para enviar atalhos. O botão esquerdo pode ser combinado com outros botões ou com a roda do mouse, mas não com teclas do teclado.

## Gravar um traçado direcional

Abra **Todos os aplicativos → Gestos de mouse → Novo gesto**. Dê um nome a ele e escolha **Como começa**: **Segurar o botão direito**, **Segurar o botão do meio**, **Segurar o botão lateral 1** ou **Segurar o botão lateral 2**. Os botões laterais correspondem a X1 e X2.

Na área de desenho, segure o botão esquerdo ou direito, desenhe e solte. A área de gravação aceita qualquer um dos dois botões, independentemente do gatilho escolhido. Segmentos retos tornam-se um traçado direcional, como `←` ou `↓→`; desenhe de novo para substituí-lo. Clique em **Escolher ação**, pesquise ou explore a [biblioteca de ações](action-library.md), selecione uma ação predefinida e preencha os parâmetros necessários. Grave um atalho personalizado com **Enviar um atalho…** no topo do seletor e use **Avançadas** para comandos, Lua ou menus; veja [Ações](actions.md). Experimente o gesto fora das configurações com o botão de disparo real.

## Gravar uma forma

Curvas como C, O ou S são gestos de forma. O gravador detecta automaticamente um traçado ou uma forma. Se necessário, clique em **Usar como forma** ou **Usar como traçado** depois de desenhar, ou escolha **+ Adicionar etapa → Desenhar uma forma**.

Desenhe a mesma forma 2–3 vezes, mantendo o mesmo ponto de partida e a mesma direção. Solte o botão após cada amostra. Pelo menos uma amostra válida é necessária para salvar; o gravador guarda até cinco amostras e permite remover amostras individuais. Acompanhe as mensagens de consistência e de conflito. Os gestos de forma são executados quando você solta o botão de disparo.

## Adicionar botões, roda ou teclas

Em **Depois**, clique em **+ Adicionar etapa**. Você pode adicionar **Desenhar um traçado**, **Desenhar uma forma**, um botão do mouse em **Clicar com um botão do mouse**, **Para cima** / **Para baixo** em **Girar a roda**, ou **Segurar uma tecla**. A última opção grava a tecla que você pressionar.

Por exemplo, comece com o botão direito e adicione um clique esquerdo, ou adicione rolar para cima para executar uma ação de volume repetidamente enquanto segura o gatilho. As etapas são ordenadas: execute-as na ordem exibida mantendo o botão de disparo pressionado. Remova uma etapa com o botão × dela.
Em **Segurar modificadores**, marque Ctrl, Shift ou Alt (e ⌘ no Mac) para usá-los junto com o botão de acionamento. No Linux, segure os modificadores primeiro. No Windows e no macOS, você também pode pressioná-los depois do botão de acionamento; um modificador mais um clique simples do botão de acionamento também funciona (por exemplo, **Shift + botão direito**). As teclas modificadoras esquerda e direita contam como a mesma tecla. Na lista de gestos, esses gestos são descritos começando pelo modificador e mostram um pequeno selo no ícone. Quando nenhum gesto usa a modificadora que você mantém pressionada, os gestos sem ela são reconhecidos normalmente.


### Segurar o botão esquerdo + teclas ou botões do mouse

Quando **Como começa** é **Segurar o botão esquerdo**, você pode adicionar teclas do teclado ou os botões direito, do meio ou laterais em **Clicar com um botão do mouse**: uma etapa (como `B`) ou uma sequência (como `E` e depois `W`, ou `1` duas vezes). Segure o botão esquerdo, pressione as teclas e solte o botão para executar a ação. Ao pressionar uma tecla que continua um gesto, uma dica na parte inferior da tela mostra as teclas pressionadas até agora, ou o nome do gesto quando resta só um e todas as suas teclas foram pressionadas. Se depois você pressionar uma tecla que não continua nenhum gesto, essa tentativa é cancelada e soltar o botão esquerdo não faz nada. O clique esquerdo normal, o arrastar e a seleção de texto não são afetados: enquanto o botão esquerdo está pressionado, só são interceptadas as teclas que continuam um gesto, e nunca Ctrl, Shift, Alt e Win. Se você não pressionar a primeira tecla do teclado em até 3 segundos depois de pressionar o botão esquerdo, nenhuma tecla do teclado é interceptada nesse pressionamento (os botões do mouse não são afetados por esse limite). Serve para manter a mão esquerda no teclado, por exemplo: arrastar para selecionar um texto, continuar segurando o botão esquerdo, pressionar `B` e soltar o botão para pesquisar a seleção no Bing. Você também pode usar só o mouse: vincule **Segurar o botão esquerdo + clicar com o botão direito** a “Copiar”, arraste para selecionar um texto, continue segurando o botão esquerdo, clique com o botão direito e solte; a seleção é copiada e nenhum menu de contexto aparece.

Se você pressionar teclas ou clicar botões do mouse sem mover o mouse depois de pressionar o botão esquerdo, o app recebe um clique esquerdo ao soltar, então segurar sobre um link ou botão o aciona. Para ações sem relação com a seleção, como fechar uma aba ou rolar até o topo, **Segurar o botão direito + clicar com o botão esquerdo** é mais adequado: esse clique esquerdo nunca é repassado ao app.

Ao soltar o botão esquerdo, o Mousetroke repassa primeiro a soltura ao app e depois executa a ação, então ações como selecionar tudo ou renomear não são desfeitas por esse clique. Ações que usam o texto selecionado (como pesquisar ou traduzir a seleção, ou uma URL ou um comando com `%MS_SELECTED_TEXT%`) leem o texto antes de soltar, e uma ação que só copia ou recorta (Ctrl+C ou Ctrl+X no Windows, ⌘C ou ⌘X no Mac) também é executada antes de soltar. Se a ação é um script Lua, um menu ou uma cópia junto com outras teclas, segurar parado sobre um texto já selecionado pode perder a seleção; use uma das ações acima.

Você também pode adicionar uma única etapa de roda (Para cima ou Para baixo em **Girar a roda**), para usos como ajustar o volume segurando o botão esquerdo: pressione o botão esquerdo sem mover o mouse e gire a roda; a ação é executada a cada passo, quantas vezes você girar. Se você moveu o mouse depois de pressionar (por exemplo, rolando enquanto seleciona texto) ou algum passo da roda já chegou ao app durante esse clique, a roda vai para o app normalmente. A roda deve ser a única etapa e não pode ser combinada com teclas. O app continua recebendo o pressionar e o soltar do botão esquerdo, então ao soltar acontece um clique onde você pressionou; o mais seguro é segurar sobre uma área vazia ou a área de trabalho.

Para gestos direcionais, **Executar assim que reconhecer** executa sem esperar a soltura. Os gestos com a roda já são executados a cada passo e não precisam disso. Formas sempre esperam a soltura. **Não mostrar o nome do gesto ao desenhar** oculta o nome desse vínculo.

## Reconhecimento e aparência

Em **Preferências → Reconhecimento**:

| Configuração | Efeito |
|---|---|
| Tempo parado até tratar como clique | Padrão de 500 ms; controle de 150–1500 ms. Fique parado sem mover por esse tempo para passar um clique/arraste normal. |
| Pausa no meio do gesto até cancelar | Padrão de 10 s; controle de 1–10 s. Depois que o rastro aparece, ficar parado por esse tempo cancela o gesto, como pressionar Esc ao desenhar: nenhuma ação é executada e o menu de contexto não aparece ao soltar. Mover o mouse, girar a roda ou pressionar outro botão ou tecla reinicia a contagem; um leve tremor não conta como movimento. Toques longos dos botões laterais e pressionamentos em que uma ação da roda já foi executada não são cancelados. |
| Sensibilidade do traçado | Padrão de 30 px; controle de 10–80 px. Valores menores reconhecem traçados mais curtos, mas facilitam gestos acidentais. |

Em **Aparência** há **Tema da interface** (Sistema, Claro ou Escuro; aplica-se imediatamente à janela de configurações). **Retorno ao desenhar** é uma prévia animada com três abas no alto: **Rastro**, **Setas de direção** e **Nome do gesto**; a barra de baixo traz a chave e as opções da aba atual. As três chaves são independentes. Por exemplo, desligando só as setas, ao desenhar você vê apenas o rastro e o nome aparece quando o gesto corresponde; **Nome do gesto** também controla o aviso **Não reconhecido** quando nada corresponde. Os números mudam com − e + ou podem ser digitados. O rastro tem espessura, cor, opacidade, **Brilho** (não disponível no Mac, ligado por padrão; desligado, resta uma linha lisa na espessura escolhida), **Desvanecer ao terminar** e **Cinza até reconhecer** (desligado por padrão; ligado, o rastro fica cinza enquanto não corresponde a um gesto). Com **Nome do gesto** ligado, ao soltar o rastro some na hora, sem desvanecer. As setas e o nome do gesto compartilham tamanho (16–96 px, padrão 24 px; pode ser aumentado em telas de alta resolução), cor e opacidade. O tempo de exibição (0,3–3 s, padrão 0,6 s: quanto tempo o nome do gesto e o aviso «não reconhecido» ficam na tela depois de um gesto) é ajustado na aba **Nome do gesto**. O rastro e o texto têm cada um uma cor e uma opacidade; a menos que você ligue **Cinza até reconhecer**, não mudam de cor quando um gesto é reconhecido. **Fundo** é a cor atrás do texto; com opacidade de 0%, não há fundo. Abaixo de 50%, o texto ganha um contorno para continuar legível. Se não quiser, desligue **Contorno do texto**, ao lado; a partir de 50%, ele fica esmaecido e sem efeito. Tamanho, cor do texto e fundo também valem para outros avisos, como o que aparece depois de copiar. O rastro também pode mudar de cor ao longo do percurso: escolha **Arco-íris** ou **Duas cores** na lista de cores dele, e as cores se repetem conforme a distância desenhada; escolha uma cor comum para voltar a uma só cor. Por último vem **Jogar uma bomba ao rabiscar (easter egg)**, ligada por padrão: quando um gesto fica longo demais e é cancelado, uma bomba cai no cursor, no máximo uma vez a cada 30 segundos e nunca em aplicativos em tela cheia. Aqui não há controle deslizante para o limiar de reconhecimento de formas.

## Encontrar, copiar e desativar

Pressione **Ctrl+F** no Windows ou **⌘+F** no Mac para pesquisar a lista atual por nome, traçado ou ação. Use **Gestos de mouse** / **Bordas da tela** e os filtros de botão/posição; **Desativado** mostra as entradas desativadas.

Em **Ordenar**, no canto superior direito da lista, você vê os gestos em ordem manual, os adicionados recentemente primeiro, por nome, por traçado ou os mais usados primeiro. Só a ordem manual muda a ordem na configuração: arraste um gesto para movê-lo, ou selecione-o e pressione Alt+↑/↓ (⌥+↑/↓ no Mac); dá para desfazer. Durante uma busca não é possível reordenar; limpe a busca primeiro. As outras opções só mudam a exibição, e a ordem por traçado deixa juntos os gestos que começam igual. Os usos vêm das estatísticas deste computador. A escolha fica salva neste computador para todos os aplicativos.

Um único clique apenas seleciona um gesto na lista. Dê um clique duplo, pressione Enter ou clique no botão ✎ à direita da linha para abrir o editor. Com o editor aberto, clicar em outro gesto passa para ele. O lado direito de cada linha mostra o que a ação realmente faz, como o domínio do site, o mecanismo de busca ou o nome da pasta; passe o mouse para ver o valor completo. A pesquisa também considera esse texto.

Clique com o botão direito em um gesto da lista e escolha **Duplicar**, ou selecione-o e pressione Ctrl+D / ⌘+D. **Copiar para / Mover para…** no menu de contexto coloca um gesto em outros aplicativos; veja [substituições por aplicativo](per-app.md). Dê à cópia um traçado diferente: desenhos idênticos em um mesmo escopo entram em conflito, então não conte com a ordem da lista para escolher a ação. Use o interruptor **Ativado** / **Desativado** do editor, ou a tecla Espaço em uma linha selecionada da lista, para desativar um gesto sem excluí-lo. Vínculos desativados deixam de reservar o gatilho por conta própria. **Renomear** no menu de contexto, ou F2 em um gesto selecionado, renomeia-o direto na lista.

Próximo: [biblioteca de gestos](gesture-library.md), [bordas da tela](screen-edges.md), [substituições por aplicativo](per-app.md), [sintaxe de envio de teclas](key-sequences.md).
