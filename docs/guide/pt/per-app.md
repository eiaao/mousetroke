---
title: "Regras por aplicativo"
description: "Adicione aplicativos, grupos de aplicativos, personalize gestos, exclua aplicativos e configure a pausa em tela cheia com exceções por aplicativo."
order: 6
---

# Regras por aplicativo

## Adicionar um aplicativo

Clique em **Adicionar aplicativo…** na barra lateral. Escolha **Definir gestos só para ele** ou **Desativar gestos nele** e então:

- Selecione uma entrada em **Em execução**.
- Clique em **Escolher uma janela** e depois na janela do aplicativo; Esc ou clique direito cancela.
- Use **Procurar…** para escolher o aplicativo.
- Arraste um aplicativo ou seu atalho para a janela de configurações. O Mac aceita pacotes `.app` e arquivos executáveis; seus escopos usam IDs de bundle quando disponíveis.

Regras do Windows podem corresponder a um nome de executável ou caminho completo, sem diferenciar maiúsculas de minúsculas. As identidades de aplicativo do Mac normalmente são como `com.apple.Safari`. Use o seletor em vez de adivinhar a identidade. O escopo do aplicativo aparece na barra lateral e pode ter seus próprios gestos de mouse e bordas da tela.

## Gestos por aplicativo e globais

**Todos os aplicativos** contém os gestos globais. Um gesto específico de um aplicativo tem prioridade sobre o gesto global correspondente. Com **Usar também os gestos globais** ativado, os vínculos globais continuam disponíveis quando os vínculos do aplicativo não corresponderem. Desative para usar apenas os gestos daquele aplicativo.

Por exemplo, adicione um navegador, crie um gesto `↓→` com o botão direito e atribua lá uma ação diferente. Os outros aplicativos mantêm a ação global de `↓→`. Para copiar uma configuração existente, use [Duplicar](gestures.md#encontrar-copiar-e-desativar) dentro do escopo dela e edite o vínculo. Para gravar um traçado uma única vez e dar a ele uma ação diferente em cada aplicativo, use a [biblioteca de gestos](gesture-library.md).

O editor de gestos mostra onde o vínculo está armazenado. Clique com o botão direito no gesto da lista e escolha **Copiar para / Mover para…**, selecione os aplicativos de destino e clique em **Copiar** ou **Mover**. Você pode escolher vários aplicativos já adicionados de uma vez ou adicionar um aplicativo pela caixa de diálogo. As cópias têm configurações independentes; mover remove o vínculo do escopo original. Se um destino já tiver o mesmo desenho, escolha se deseja ignorá-lo ou substituí-lo. A operação inteira pode ser desfeita pelo aviso. Um vínculo copiado para um aplicativo com os gestos desativados é mantido, mas só será executado depois que os gestos forem ativados nele.

## Área de trabalho

**Área de trabalho** na barra lateral reúne os gestos desenhados em uma parte vazia da área de trabalho. Funciona como o escopo de um aplicativo: você pode dar a ela gestos próprios, escolher **Usar também os gestos globais** ou desativar **Usar gestos**. No Windows, ela usa por padrão os gestos globais e as bordas da tela, além de dois gestos da área de trabalho: o desenho de **Nova aba** cria uma nova pasta, e manter o botão direito pressionado enquanto se clica com o botão esquerdo renomeia o ícone selecionado.

Na área de trabalho, fechar, minimizar, maximizar ou fixar uma janela, sair de um aplicativo e forçar o encerramento de um aplicativo são ignorados, para que não abram a caixa de desligamento nem encerrem o Explorador de Arquivos.

As configurações trazidas de uma versão anterior não têm **Área de trabalho**, nem aquelas em que você a removeu: escolha **Área de trabalho** no topo da lista **Adicionar aplicativo…**, ou use **Escolher uma janela** e clique na área de trabalho. No Windows, ao adicioná-la, vêm os dois gestos integrados. Com **Usar também os gestos globais** desativado, as bordas da tela globais herdadas deixam de responder na área de trabalho; as bordas da tela definidas na própria **Área de trabalho** continuam funcionando.

No Mac, a **Área de trabalho** pode ser adicionada das duas formas e começa vazia; enquanto você não a adicionar, os gestos desenhados nela valem para o aplicativo em primeiro plano. Depois de adicionada, eles funcionam nas partes vazias da mesa e sobre os ícones, e os widgets da mesa mantêm o próprio menu de contexto; as janelas do Finder continuam contando como Finder. Uma **Área de trabalho** sincronizada do Windows também funciona no Mac, mas os dois gestos integrados dela enviam teclas do Windows; no Mac, troque-as por `#+n` (nova pasta) e `{ENTER}` (renomear). As teclas dos gestos da mesa agem onde o gesto começa. Se você começar em um ícone não selecionado, ele é selecionado primeiro. Se começar em um ícone selecionado ou em uma parte vazia, as teclas são enviadas na hora quando a mesa está em foco, e a seleção é mantida, mesmo com vários ícones. Se a mesa não estiver em foco, por exemplo porque você está usando uma janela do Finder, o Mousetroke primeiro clica uma vez no ponto inicial e devolve o ponteiro ao lugar: uma parte vazia não muda a seleção, e um ícone passa a ser o único selecionado. Se uma tecla modificadora ou um botão do mouse estiver pressionado, se o ponto inicial estiver coberto, se você pressionar uma tecla ou um botão nesse meio-tempo ou se a mesa não ficar pronta em 1 segundo, nada é enviado e aparece “Clique primeiro na mesa e desenhe o gesto de novo”. Sequências só com cliques ou rolagem não precisam do foco e são executadas diretamente. O clique automático foi testado no macOS 27; se não funcionar em uma versão anterior, aparece a mesma mensagem.

No Linux, a **Área de trabalho** só pode ser adicionada pela lista **Adicionar aplicativo…**; ela começa vazia e não oferece bordas da tela.

## Grupos de aplicativos

Coloque um tipo de aplicativo em um mesmo grupo e os gestos do grupo valem para todos os aplicativos dele, sem configurar um por um. Clique em **Grupo** no topo da barra lateral para criar um: comece pelos sugeridos **Navegadores**, **Editores de código**, **Escritório** e **Bate-papo** (só aparecem os aplicativos detectados neste computador; dá para adicionar ou remover) ou crie um grupo vazio. Nome e ícone podem ser alterados; o ícone pode ser um embutido ou o de um aplicativo do grupo. Uma instalação nova (primeira execução, ainda sem arquivo de configuração) vem só com os grupos que têm pelo menos um aplicativo detectado neste computador; sem nenhum aplicativo de escritório, por exemplo, não há o grupo **Escritório**. Eles não têm gestos, então o comportamento é o mesmo de quando não há grupos, e cada um mantém a lista completa de aplicativos sugeridos, assim um aplicativo parecido instalado depois entra automaticamente. Na janela de novo grupo, os integrados aparecem em **Grupos sugeridos**: os que não têm nenhum aplicativo detectado neste computador ficam ocultos, e os que você já criou aparecem por último (ainda dá para criar outro).

Na página do grupo é possível adicionar e remover seus aplicativos, definir **Usar gestos**, **Usar também os gestos globais** e **Em tela cheia**, e adicionar gestos e cantos de acionamento como em um aplicativo. Um aplicativo só pode pertencer a um grupo: troque em **Grupo** na página do aplicativo, ou adicione-o na página de um grupo para tirá-lo do grupo antigo. Os grupos da barra lateral se expandem para listar seus aplicativos logo abaixo, e a linha do grupo mostra quantos gestos ele tem. Aplicativos sem configurações próprias também aparecem; abra um para adicionar gestos só para ele. Ao adicionar um aplicativo, você pode escolher o grupo na hora; adicionando pela página de um grupo, esse grupo já vem selecionado.

Você também pode usar uma imagem sua como ícone do grupo: clique em **Enviar imagem…** na escolha de ícone (PNG, JPG, WebP, SVG ou ICO) e arraste e dê zoom para recortar um quadrado. A imagem é reduzida a um ícone pequeno e salva no arquivo de configuração, então acompanha as configurações exportadas. Na barra lateral, clique no grupo selecionado para expandi-lo ou recolhê-lo. Clique com o botão direito em um grupo ou aplicativo para abrir um menu com novo gesto, renomear, alterar ícone, adicionar apps, mover para o grupo, ativar ou desativar, alternar **Usar também os gestos globais**, ou excluir. Pressione F2 com um grupo ou aplicativo selecionado para renomeá-lo direto na barra lateral. Também é possível arrastar: solte um aplicativo sobre um grupo para colocá-lo nele, fora de qualquer grupo para tirá-lo, ou entre dois aplicativos para posicioná-lo ali; arraste os grupos para reordená-los. Os aplicativos ficam em ordem de nome até você arrastá-los; depois sua ordem é mantida e os novos vão para o fim. A ordem só afeta a barra lateral. Esc cancela o arraste. Clique com o botão direito em uma área vazia da lista para adicionar um aplicativo ou criar um grupo.

A ordem de correspondência é aplicativo → grupo → **Todos os aplicativos**: primeiro os gestos do próprio aplicativo, depois os do grupo e por fim os globais. Se um aplicativo desativa **Usar também os gestos globais**, nem os gestos do grupo nem os globais são usados; se um grupo desativa **Usar também os gestos globais**, seus aplicativos usam só os próprios gestos e os do grupo. Se um grupo desativa **Usar gestos**, os aplicativos dele sem configuração própria não respondem a gestos, e os que têm configuração própria seguem a sua. **Em tela cheia** segue a configuração do aplicativo; quando ele escolhe “Seguir ajuste global”, o grupo é consultado em seguida.

Excluir um grupo também exclui os gestos dele, mas as configurações próprias dos aplicativos são mantidas. Se o grupo tem gestos, pede-se confirmação antes, listando os aplicativos afetados. A exclusão pode ser desfeita.

Na primeira vez que se salva uma configuração com grupos, a anterior é copiada para `config.v2.bak.json`. As versões 0.3.10 e anteriores não conseguem ler uma configuração com grupos, então não faça downgrade depois de usar grupos; se precisar voltar, exclua os grupos antes ou restaure este backup.

## Desativar gestos em um aplicativo

Selecione o aplicativo na barra lateral e desative **Usar gestos**. Isso desativa os gestos dele, os gestos globais e os gatilhos de borda da tela. Os botões direito, do meio e laterais passam direto normalmente. Os vínculos armazenados permanecem; ao reativar **Usar gestos**, eles são restaurados. O botão de lixeira **Remover este aplicativo**, no canto superior direito da página do aplicativo, remove o escopo específico do aplicativo.

Para deixar só um botão para o aplicativo, não é preciso desativar todos os gestos. Em **Botões do mouse desativados**, na página do aplicativo ou do grupo, selecione o botão direito, o do meio ou os laterais. Por exemplo, se o seu programa de CAD gira a vista com o botão do meio, desative-o e os gestos com o botão direito continuam funcionando. Um botão desativado vai direto para o aplicativo: os gestos que começam com ele (globais, do grupo e do próprio aplicativo) e “borda da tela + esse botão” não são executados. Gestos que começam com outro botão, como direito + meio, não são afetados. Botões desativados em um grupo valem para todos os aplicativos dele e não podem ser reativados na página de um aplicativo; os aplicativos com **Usar também os gestos globais** desativado não são afetados.

Isso é útil para área de trabalho remota, máquinas virtuais, modelagem 3D, ferramentas de design e editores de jogos que usam arrastar com o botão direito/do meio. A lista **Sugestão de desativação** do seletor mostra os aplicativos conhecidos dessas categorias detectados neste computador e pode desativá-los todos de uma vez.

No Windows, você também pode digitar na caixa de busca do seletor o nome de arquivo de um programa, como `photoshop.exe`; separe vários nomes com vírgulas ou espaços para desativá-los todos de uma vez. A correspondência usa o nome do arquivo, ignora maiúsculas e minúsculas e vale onde quer que o programa esteja instalado.

Você também pode atribuir a um gesto a ação **Desativar gestos neste aplicativo**: desenhe-o em um aplicativo para desativar os gestos nele. Os gestos não podem reativá-los nesse aplicativo; abra as configurações novamente e ative **Usar gestos** de novo.

## Tela cheia e primeira execução

A pausa automática em tela cheia está ativada por padrão: o motor evita iniciar gestos e gatilhos de borda enquanto o aplicativo em primeiro plano for detectado como tela cheia. Ela cobre jogos em tela cheia, vídeos e apresentações; é separada do estado de pausa manual. No Windows, a detecção verifica uma janela sem bordas cobrindo o monitor dela e exclui janelas da área de trabalho/shell. O Mac compara a janela do aplicativo em primeiro plano com os limites da tela. Por isso, um aplicativo com aparência de tela cheia pode se comportar diferente nas duas plataformas.

Desative “Pausar gestos em tela cheia” nas preferências para mudar o ajuste global. Em “Em tela cheia”, cada aplicativo oferece “Seguir ajuste global”, “Manter ativos” e “Pausar gestos”; a escolha explícita do aplicativo tem prioridade. Para usar gestos globais no Chrome em tela cheia, adicione o Chrome, mantenha a herança dos gestos globais e escolha “Manter ativos”. Não é preciso criar gestos próprios. A pausa manual e as exclusões continuam valendo.

Para um jogo em janela ou área de trabalho remota, adicione uma exclusão explícita. Para pausar em todo lugar, use o [comando da área de notificação/barra de menus ou o atalho de pausa](getting-started.md#pausar).

O guia de primeiros passos mostra os aplicativos detectados que normalmente precisam do próprio arrastar do mouse. As entradas marcadas são desativadas quando você o conclui. Revise-as antes de continuar. A configuração integrada do Mac também inclui escopos desativados para os aplicativos de exclusão sugeridos que estão instalados neste computador (os que não estão instalados ficam de fora); eles não têm vínculos próprios. Você pode alterar as exclusões depois pela barra lateral.

Próximo: [biblioteca de gestos](gesture-library.md), [ações](actions.md), [backup da configuração](config.md), [solução de problemas](troubleshooting.md).
