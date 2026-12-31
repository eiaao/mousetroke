---
title: "Cantos e bordas da tela"
description: "Configure cantos de acesso rápido, rolagem na borda para volume e brilho, cliques na borda e gestos de esfregar no Windows e no Mac."
order: 4
---

# Cantos e bordas da tela

**Linux · Plasma** — Todos os cantos vêm desativados. Ative o canto inferior direito para mostrar a área de trabalho ao mover o ponteiro até ele. O Linux só oferece suporte aos quatro cantos. Não é possível adicionar etapas. Arrastar com o touchpad até um canto ativo também pode executar a ação. Os gestos de brilho ajustam todas as telas compatíveis com o Plasma ao mesmo tempo.

## Experimente os padrões

Em **Todos os aplicativos → Bordas da tela**, todos os vínculos de canto ou borda são editáveis.

| Gatilho | Padrão no Windows | Padrão no Mac |
|---|---|---|
| Empurrar para o canto inferior esquerdo | Menu Iniciar | Spotlight |
| Empurrar para o canto inferior direito | Mostrar a área de trabalho | Mostrar a Mesa (F11) |
| Empurrar para o canto superior esquerdo | Trocar de aplicativo (Alt+Tab) | Mission Control (Control+Up) |
| Empurrar para o canto superior direito | Visão de tarefas (Win+Tab) | Vínculo inicialmente desativado |
| Rolar na borda superior | Aumentar / diminuir volume | Aumentar / diminuir volume |
| Clique com o botão do meio na borda superior | Sem som | Sem som |
| Clique com o botão direito na borda superior | Reproduzir / pausar | Reproduzir / pausar |
| Rolar na borda inferior | Aumentar / diminuir brilho | Vínculos de brilho inicialmente desativados |
| Esfregar a borda direita para cima/baixo duas vezes | Vínculo do Gerenciador de Tarefas; ative antes Executar assim que reconhecer | Monitor de Atividade |

As ações de canto não precisam de botão: empurre o cursor contra o canto. A rolagem e os cliques na borda exigem o cursor encostado na borda escolhida. Esfregar significa mover ao longo da borda nas direções gravadas, em vez de girar a roda.

## Configurar um gatilho de borda

1. Escolha **Bordas da tela → Nova borda** no escopo do aplicativo desejado ou em **Todos os aplicativos**.
2. Em **Como começa**, escolha **Borda da tela** e selecione um lado ou canto no diagrama.
3. Deixe **Depois** vazio para uma ação de canto, ou use **+ Adicionar etapa** para adicionar rolar para cima/baixo, um clique do mouse ou um traçado ao longo da borda.
4. Escolha uma [ação](actions.md). Para volume, escolha **Mídia e sistema → Aumentar volume** ou **Diminuir volume**. Com a roda, a ação é executada a cada passo, sem outro ajuste; ative **Executar assim que reconhecer** para esfregar sem botão.

Para esfregar, adicione **Desenhar um traçado** e grave as direções alternadas. Um exemplo útil é `↑↓↑↓` contra a borda direita. Experimente com uma ação inofensiva, como um toast de Lua, antes de atribuir algo disruptivo.

## Vários monitores

As bordas externas e os cantos de cada monitor podem acionar ações, ou seja, os lugares onde o cursor para ao ser empurrado. A divisa entre dois monitores não conta como borda, para evitar acionamentos acidentais ao mover o cursor para o outro monitor. Um canto que encosta em outro monitor também não conta como canto: por exemplo, se há outro monitor à direita do canto superior direito, ele vale apenas como borda superior.

## Brilho e diferenças entre plataformas

O **Aumentar brilho** / **Diminuir brilho** do Windows começa pelo monitor sob o cursor, ajusta por padrão em 10 pontos percentuais e mostra o resultado. Ele tenta DDC/CI e depois WMI. Monitores externos precisam suportar e permitir DDC/CI. O fallback WMI usa o primeiro dispositivo de brilho do WMI, normalmente um painel integrado; ele não corresponde ao monitor do cursor. Se ambas as rotas falharem, aparece uma mensagem na tela. Para mudar o passo, use **Aumentar brilho** ou **Diminuir brilho** da [biblioteca de ações](action-library.md).

O **Mídia e sistema → Aumentar brilho** / **Diminuir brilho** do Mac envia eventos das teclas de brilho do sistema para a tela integrada. Ele não seleciona a tela sob o cursor e não suporta monitores DDC/CI externos. Os padrões da borda inferior vêm desativados. No Mac, as APIs de Lua para brilho só funcionam com a tela integrada, não com monitores externos.

No Mac, o Mousetroke avisa se um canto de acesso rápido do sistema coincidir com um canto configurado. Altere uma das atribuições para evitar ações concorrentes. Atalhos do sistema como F11 ou Control+Up dependem das configurações de atalhos do macOS.

As exclusões de aplicativos também suprimem os gatilhos de borda; a detecção de tela cheia faz o mesmo por padrão. Veja as [regras por aplicativo](per-app.md) quando uma borda funciona em um aplicativo e não em outro.
