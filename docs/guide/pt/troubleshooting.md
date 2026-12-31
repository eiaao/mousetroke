---
title: "Solução de problemas"
description: "Corrija gestos de mouse que não disparam, permissões do macOS, atalhos ausentes, entrada de texto com IME e erros de Lua."
order: 12
---

# Solução de problemas

## Os gestos não disparam

Primeiro teste um gesto integrado simples em uma janela de navegador normal, fora de tela cheia.

- Verifique o menu da área de notificação/barra de menus. No Windows, selecione **Retomar gestos** se oferecido; no Mac, clique em **Pausar gestos** de novo se estiver marcado. Confira **Preferências → Atalho de pausar / retomar** se um atalho pausou o motor.
- Confira “Preferências → Pausar gestos em tela cheia” e “Em tela cheia” no aplicativo. Por padrão, gestos do mouse e gatilhos de borda são pausados; escolha “Manter ativos” ou saia da tela cheia e tente novamente.
- No Windows, algumas janelas UWP pertencem a `ApplicationFrameHost.exe`, então as exceções do aplicativo real não correspondem. Sem uma regra para o host, vale o ajuste global.
- Selecione o aplicativo nas configurações e confira se **Usar gestos** está ativado. Verifique também o interruptor **Ativado** / **Desativado** do vínculo individual, **Usar também os gestos globais**, o botão de disparo e quaisquer etapas extras.
- Mova-se logo após pressionar o botão e desenhe um traçado mais longo. Ajuste o **Tempo parado até tratar como clique** e a **Sensibilidade do traçado** nas Preferências.
- Se faltar retorno visual, confira em **Preferências** → **Retorno ao desenhar** as três chaves **Rastro**, **Setas de direção** e **Nome do gesto**. Um rastro oculto, por si só, não significa que o reconhecimento esteja desligado.

No Windows, a entrada usa `SendInput`. Uma instância iniciada normalmente pode não conseguir enviar teclas/cliques para um aplicativo elevado por causa da UIPI do Windows. Teste primeiro em um aplicativo sem elevação; se precisar controlar uma janela de administrador, execute o Mousetroke com a elevação correspondente. Isso não permite o envio para a área de trabalho segura.

No Mac, confira a **Acessibilidade** para a cópia instalada. Se a configuração inicial ainda pedir **Monitoramento de Entrada**, conceda também. As mudanças de permissão podem levar alguns segundos para serem detectadas. Use **Reiniciar Mousetroke** quando oferecido, se a entrada ainda não iniciar. Os gestos não precisam da permissão de Gravação de Tela; o reconhecimento de texto e o envio de capturas à IA precisam dela, e o macOS pede no primeiro uso. Quando os Ajustes do Sistema abrem para conceder uma permissão, uma pequena janela auxiliar aparece ao lado para você arrastar o ícone do app diretamente para a lista caso ele ainda não esteja lá. Mover ou substituir uma cópia pelo navegador pode exigir nova aprovação de primeira abertura. Você também pode conferir o status de Acessibilidade, Monitoramento de Entrada e Gravação de Tela e Áudio do Sistema e autorizá-los a qualquer momento em **Preferências → Permissões do sistema**.

## SmartScreen ou Gatekeeper bloqueia a primeira abertura

Windows: obtenha o executável oficial na página de versões, verifique a soma de verificação e use **Mais informações → Executar assim mesmo**. Mac: instale em Aplicativos e use **Ajustes do Sistema → Privacidade e Segurança → Abrir Mesmo Assim**; versões mais antigas do macOS também suportam **clique direito → Abrir**. Veja a [instalação](getting-started.md) para a sequência completa.

## Um aplicativo não recebe as teclas

Experimente o atalho no teclado físico. As teclas vão para a janela que estava sob o cursor quando o gesto começou, então desenhe o gesto sobre a janela de destino. Nos gestos das bordas da tela, elas vão para o aplicativo em primeiro plano. Use a [sintaxe correta](key-sequences.md): `^` é Control, enquanto `#` é Command no Mac. Separe etapas dependentes com um breve `{SLEEP 100}` se o aplicativo precisar de tempo para abrir um menu ou diálogo.

As sequências de teclas no Mac ignoram tokens de teclas de mídia/volume, Insert, Print Screen, Break e F21–F24. Use **Mídia e sistema** para ações de mídia/volume. As opções sem suporte estão marcadas no editor; inspecione também o log.

Ctrl+Alt+Del é uma Sequência de Atenção Segura do Windows e não pode ser enviado como entrada sintética comum. Use Ctrl+Shift+Esc para o Gerenciador de Tarefas, a ação **Bloquear tela** para bloquear, ou `shutdown /l` para encerrar a sessão. Os detalhes estão na [sintaxe de envio de teclas](key-sequences.md#por-que-ctrlaltdel-não-pode-ser-enviado).

## IME ou saída de texto incorreta

Os caracteres comuns do envio de teclas representam posições do teclado americano (US), não texto Unicode arbitrário. Letras maiúsculas sozinhas não adicionam Shift. O `ms.keys(text, true)` do Lua emite texto Unicode, mas ainda interpreta caracteres de sintaxe como `^` e `{`.

Para texto com muita pontuação, texto não latino ou aplicativos com tratamento de IME incomum, use a [receita de colar e restaurar pela área de transferência](lua-examples.md#colar-e-restaurar-o-texto-da-área-de-transferência). A restauração com estas APIs preserva somente texto, não imagens nem outros formatos da área de transferência. Alguns aplicativos precisam de um atraso maior antes da restauração da área de transferência.

## Erros de Lua

Confirme que o código define `function ms_action(...) ... end`. O tempo de execução grava erros de carregamento e de execução no [log do tempo de execução](config.md#locais-dos-arquivos). Abra-o por **Sobre → Abrir log**. Use `ms.log` para valores e `ms.show_toast` para um ponto de verificação breve na tela. Uma função sem suporte no Mac pode apenas registrar um aviso e devolver `nil`; não trate um valor ausente como sucesso.

As chamadas de descoberta/estado de janela do Mac exigem a permissão de Acessibilidade; as consultas de estado de teclas devolvem falso sem ela. Confira primeiro essa permissão se faltarem resultados. Sempre no topo entre aplicativos continua sem suporte; as funções de brilho do Lua só funcionam com a tela integrada. Nas duas plataformas, `ms.get_brightness` / `ms.set_brightness` devolvem nil na falha.

O limite de alocação do Lua é 8 MiB. Não há tempo limite de execução de script; evite loops infinitos e veja [Noções básicas de Lua](lua-basics.md#tempo-de-execução-e-limites) para o comportamento de bloqueio.

## Área de trabalho remota e jogos

Área de trabalho remota, máquinas virtuais e aplicativos 3D/jogos podem precisar dos mesmos botões do mouse para arrastar ou tratar a entrada sintética de forma diferente. Adicione uma [exclusão por aplicativo](per-app.md) ou pause enquanto os usa. Jogos em janela podem precisar de uma exclusão explícita porque a detecção de tela cheia não se aplica. Teste atalhos em um aplicativo local comum para separar um problema de sequência de teclas do tratamento de entrada do aplicativo.

## Relatar um bug

Em **Sobre → Comentários e sugestões**, clique em **Relatar no GitHub**. O aplicativo gera um diagnóstico (versão, sistema, monitores, resumo das configurações e log recente), salva-o na pasta do log, copia-o para a área de transferência e abre um formulário pré-preenchido das [Issues do GitHub](https://github.com/eiaao/mousetroke/issues); cole-o no campo “Log excerpt”. Sem conta no GitHub, clique em **Enviar e-mail** e anexe o arquivo de diagnóstico. Informe também o aplicativo afetado, o gesto e a ação, o resultado esperado e os passos para reproduzir, e anexe uma configuração exportada mínima, se útil. O diagnóstico substitui o nome de usuário nos caminhos, mas ainda contém nomes de programas e o log recente; revise-o quanto a texto privado, títulos de janela, caminhos e argumentos de comando antes de compartilhá-lo.
