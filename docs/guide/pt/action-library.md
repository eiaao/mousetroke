---
title: "Biblioteca de ações"
description: "Escolha ações prontas, defina seus parâmetros e consulte o catálogo completo para Windows e Mac."
order: 5.5
---

# Biblioteca de ações

**Linux** — O pactl ajusta separadamente cada fluxo de reprodução do processo da janela de destino ou do aplicativo escolhido entre 0 e 100%. Correspondências incertas são ignoradas. Processos de áudio separados podem não ser detectados.

As ações predefinidas descrevem o que você quer fazer, como fechar uma aba ou centralizar uma janela. O Mousetroke guarda o ID e os parâmetros da ação e escolhe a implementação para Windows ou Mac ao executá-la. Os atalhos de navegadores e editores continuam dependendo do suporte do aplicativo que os recebe.

## Escolher uma ação

1. Crie ou selecione um gesto e clique em **Escolher ação**, ou em **Trocar** em uma ação existente.
2. Pesquise por nome, descrição, apelido ou escrita do atalho, como `ctrl+w` no Windows ou `cmd+w` / `⌘w` no Mac. A pesquisa abrange todas as categorias. Sem pesquisar, explore **Frequentes**, **Navegador**, **Edição**, **Texto**, **Janelas**, **Área de trabalho e sistema**, **Capturas de tela**, **Mídia**, **Abrir**, **Diversão**, **Mousetroke** ou **Avançadas**.
3. Escolha um resultado. Ações com parâmetros abrem um formulário: digite texto, escolha um formato de data ou serviço de pesquisa, ou informe uma URL, um arquivo, uma pasta ou um aplicativo. Clique em **Usar esta ação** para confirmar. Ações indisponíveis ficam desativadas e informam a limitação da plataforma; a categoria **Capturas de tela** mostra apenas as disponíveis.
4. Experimente o gesto fora das configurações. Se o nome do gesto estiver vazio, ele acompanha o nome da ação selecionada. Os itens de menu usam o mesmo seletor.

Ao abrir o seletor, o campo de pesquisa recebe o foco. Use as setas para cima e para baixo para percorrer os resultados disponíveis e Enter para selecionar. Esc fecha primeiro o formulário de parâmetros e depois o seletor. Em campos de texto com várias linhas, Ctrl+Enter ou Command+Enter confirma o formulário.

**Converter em ação avançada** substitui uma ação predefinida pelas teclas, operação de janela, URL, aplicativo, comando ou tecla de sistema editáveis da plataforma atual. A confirmação explica que a conversão é irreversível: o resultado deixa de acompanhar os padrões de plataforma ou idioma da ação predefinida. Ações nativas de disposição de janelas, energia, texto literal, data e hora, cópia sem formatação, pausa e configurações mantêm o formato predefinido; seus cartões explicam por que a conversão não está disponível. **Enviar um atalho…**, no topo do seletor, grava uma combinação de teclas na hora; a categoria **Avançadas**, no fim da lista, oferece comandos, Lua e menus. A [referência de ações avançadas](actions.md) também descreve os editores existentes.

## Texto, janelas e energia

- **Inserir texto** escreve o texto literalmente, incluindo espaços, quebras de linha, caracteres chineses, emojis e caracteres como `^+#{ENTER}`. **Colar e restaurar área de transferência** é o método padrão: usa temporariamente a área de transferência e restaura seu **texto** anterior após uma breve espera. Se ela contiver imagens, HTML, listas de arquivos ou outros dados que não sejam texto, ou não puder ser verificada, o texto será digitado diretamente, sem alterar a área de transferência. `paste_delay_ms` só aparece com `paste`: a interface permite 50–5000 ms, com padrão de 150 ms. **Digitar caracteres** usa entrada Unicode sem a área de transferência. Os dois métodos enviam a entrada ao aplicativo que recebe o teclado.
- **Inserir data e hora** usa o relógio local do sistema e o método de saída escolhido. Os formatos incluem data ISO, data chinesa, data dos EUA, hora e data com hora. Um padrão personalizado aceita `YYYY`, `MM`, `DD`, `HH`, `mm` e `ss`, diferenciando maiúsculas e minúsculas. Os demais caracteres são literais; aspas simples protegem texto literal e `''` insere uma aspa. Por exemplo, `YYYY-MM-DD HH:mm:ss` produz uma marca de data e hora. Aspas não fechadas são rejeitadas.
- **Copiar seleção sem formatação** envia Ctrl+C / Command+C, espera até 500 ms por uma mudança na versão da área de transferência e então substitui o conteúdo copiado apenas pelo texto. Se a cópia não terminar ou não contiver texto, informa a falha e mantém o conteúdo da área de transferência. Selecione texto e mantenha o foco nesse aplicativo antes de usar a ação.
- As ações de disposição usam o mesmo alvo do gesto que as demais ações de janela: a janela sob o cursor quando o gesto começa. O Windows usa o posicionamento nativo de janelas; o Mac usa Acessibilidade e a área útil da tela. Os tamanhos mínimos de janela e as restrições dos aplicativos podem impedir uma divisão exata em meia tela. No Mac, saia primeiro da tela cheia nativa. **Mover para a próxima tela** percorre as telas em uma ordem estável, mantém a posição relativa e a maximização, e não faz nada se houver apenas uma tela.
- Depois de **Desligar tela**, uma entrada pode reativar as telas. **Suspender** solicita a suspensão normal do sistema, que pode ser negada pela conta ou pelas políticas do sistema. Se uma ação nativa falhar, uma linha será escrita no log e uma mensagem breve aparecerá na tela. **Pausar / retomar gestos** usa o mesmo estado de pausa da bandeja e do atalho; use um desses meios para retomar os gestos pausados. **Abrir configurações** abre a janela habitual.

## Captura de tela, reconhecer texto e fixar na tela

As quatro ações estão disponíveis no Windows e no macOS 14 ou posterior. “Capturar e anotar” congela a tela inteira; depois de selecionar uma área ou clicar em uma janela, você pode anotar, capturar cores e então copiar ou salvar como PNG. “Capturar e reconhecer texto” lê o texto de uma área, e “Capturar e enviar à IA” envia a captura ao modelo que você configurou para explicar, resumir, traduzir ou extrair uma tabela. Todas podem usar a área desenhada com um gesto: desenhe um círculo ou um retângulo e, ao soltar, o contorno dele passa a ser a seleção. Se a área for pequena demais, você mesmo faz a seleção. No reconhecimento de texto também há “Ajustar antes”, e as quatro podem ser configuradas para você sempre selecionar. “Capturar e fixar na tela” fixa no lugar, por padrão, a área desenhada pelo gesto, sem abrir a tela de captura; se a área for pequena demais ou o acionamento não desenhar um traço, você mesmo faz a seleção, e ela é fixada ao soltar o mouse.

**Linux** · [Capturar e anotar](actions.md) · `kde-spectacle` + `kdialog` — As imagens são copiadas em PNG. WASD ajusta o ponto de amostragem da cor. Ctrl+T reconhece e copia localmente o texto da imagem anotada; o texto ocultado não é reconhecido.

**Windows · macOS 14+ · Linux** · Controles da tela de captura:

| Para fazer | Ação |
|---|---|
| Selecionar | Arraste para selecionar uma área ou clique para escolher a janela sob o mouse; arraste uma borda ou um canto para ajustar e use as setas para refinar (Ctrl para ampliar, Shift para reduzir); Ctrl+A seleciona o monitor atual, R restaura a última seleção; WASD move o cursor em 1 pixel. Depois de desenhar anotações, a seleção não pode mais ser arrastada nem refinada; ajuste-a antes de anotar. Ctrl+A ou R ainda trocam a seleção e descartam as anotações |
| Anotar | Escolha Retângulo, Elipse, Seta, Caneta, Marca-texto, Texto, Mosaico ou Desfoque na barra de ferramentas; segure Shift para desenhar um quadrado, um círculo ou uma seta em passos de 45°; a roda do mouse muda a espessura e a cor é escolhida no painel |
| Modificar anotações | Sem ferramenta selecionada, clique em um retângulo, uma elipse ou uma seta para selecioná-lo; depois arraste, redimensione pelas alças, mude a cor e a espessura ou pressione Delete para excluir; com a ferramenta Texto, clique em um texto existente para continuar editando ou mantenha pressionado e arraste para movê-lo |
| Desfazer, refazer | Ctrl+Z, Ctrl+Y |
| Copiar | Enter, Ctrl+C ou clique duplo na seleção; a área de transferência recebe ao mesmo tempo um bitmap e um PNG. Quando a tela foi aberta pela ação “Capturar e reconhecer texto”, essas teclas reconhecem o texto |
| Salvar | Ctrl+S para salvar como; Ctrl+Shift+S para salvar rapidamente na pasta definida na ação, ou em “Imagens\Mousetroke” se estiver vazia |
| Reconhecer texto | Ctrl+T ou “Reconhecer texto” na barra de ferramentas |
| Fixar na tela | (Windows · macOS 14+) F3 ou o alfinete da barra de ferramentas |
| Capturar uma cor | A lupa aparece automaticamente durante a seleção; ao anotar, Alt a mostra ou oculta; C copia a cor sob o mouse e Shift alterna entre hexadecimal e RGB |
| Sair | Esc; o clique direito volta um nível por vez: descartar o que está sendo desenhado, desmarcar, soltar a ferramenta, cancelar a seleção e, por fim, sair |

**Windows** · Mecanismos de “Reconhecer texto”:

- **Automático**: usa o WeChat quando o componente de OCR do WeChat local está disponível e passa para o mecanismo integrado ao Windows se o reconhecimento do WeChat falhar.
- **Integrado ao Windows**: usa o reconhecimento de texto do sistema, que exige o idioma correspondente instalado. Se faltar, adicione um idioma em Configurações do Windows, em “Hora e idioma > Idioma e região”.
- **WeChat**: chama o componente de OCR do WeChat 4.x instalado neste computador. É preciso antes usar uma vez “Extrair texto” em uma imagem no WeChat para baixar o componente. O Mousetroke não inclui nenhum arquivo do WeChat; após uma atualização do WeChat, pode deixar de funcionar por um tempo, e então “Automático” passa para o mecanismo integrado ao Windows.
- **Modelo de IA**: envia a captura ao serviço que você configurou. Só há envio se você escolher este mecanismo; “Automático” nunca o usa. A imagem é comprimida antes e, se você selecionou a área manualmente, é enviada a imagem com as anotações.

Por padrão, o resultado aparece em um pequeno painel ao lado da seleção, onde você pode selecionar texto, copiar, traduzir ou pesquisar. Com “Após reconhecer” em “Copiar direto”, ele vai para a área de transferência sem mostrar o painel; as ações de reconhecimento criadas antes desta versão continuam copiando direto. Quando o mecanismo é “Modelo de IA” e o modelo pode traduzir, ele é usado primeiro e a tradução fica no painel; caso contrário, o serviço de tradução escolhido abre no navegador. Se você adicionar anotações, o WeChat e o Windows reconhecem o texto da imagem anotada. O texto ocultado não é reconhecido. Se nenhum texto for encontrado ou o mecanismo não estiver disponível, a área de transferência não muda e só aparece um aviso. Nem a imagem nem o texto reconhecido são gravados no log.

No Mac, Automático e WeChat usam o reconhecimento integrado. O reconhecimento e as consultas com IA compartilham o provedor e salvam a chave nas Chaves do macOS. Ao escolher a IA, a captura da área é enviada ao serviço configurado. A pesquisa e a tradução na web enviam o texto ao site escolhido. O reconhecimento requer a permissão de gravação de tela, porque o reconhecimento de texto começa com uma captura da tela. O macOS pede a permissão no primeiro uso. Depois de permitir, basta circular o texto novamente, sem reiniciar. Sem a permissão, nada é capturado nem lido. Ao selecionar a área você mesmo, pressione Return, clique duas vezes ou use o botão de reconhecer texto; ajuste com as setas (segure ⌥ para ampliar e ⇧ para reduzir), ⌘A seleciona a tela inteira e Esc sai. No Mac, pressione ⌘C para copiar a imagem fixada. Para ajustar a opacidade, role com ⌘ pressionado ou use o controle deslizante do menu de contexto. Se F3 abrir o Mission Control, pressione Fn+F3.

Uma imagem fixada permanece no local da captura e continua depois que a tela de captura é fechada; você pode fixar várias ao mesmo tempo. Arraste para mover, arraste uma borda ou um canto ou use a roda para ampliar ou reduzir, Ctrl+roda para mudar a opacidade, clique duplo ou Esc para fechar e Ctrl+C para copiar; o menu de contexto também oferece Salvar como, Reconhecer texto e Tamanho real. Para mostrar só uma parte da imagem, segure Shift ao arrastar uma borda ou um canto, ou escolha Ajustar área visível no menu de contexto e depois arraste; pressione Enter ou Esc ou clique fora da imagem para terminar. O original é mantido: arraste para fora para recuperá-lo ou escolha Mostrar imagem completa no menu de contexto. Copiar, Salvar como e Reconhecer texto usam só a parte visível.

### Capturar e enviar à IA

- **Configuração**: na primeira vez, escolha o provedor e o modelo, informe a chave de API e faça o teste para salvar. “Capturar e enviar à IA” e o reconhecimento de texto pelo modelo de IA compartilham essa configuração. A chave é salva criptografada neste PC e nunca é incluída nas configurações exportadas ou sincronizadas.
- **O que fazer**: escolha explicar, resumir, traduzir, extrair uma tabela ou resolver, ou escreva com suas palavras em “Instruções”.
- No Mac, o painel exibe a formatação Markdown e “Copiar” mantém a resposta original.
- **Windows** · **Resultado**: o painel mostra uma miniatura da captura e depois a resposta. Clique na miniatura para ampliá-la no painel; outro clique ou Esc a reduz. O Markdown aparece formatado, e **Copiar** entrega o texto original do modelo; só uma tabela é copiada em um formato que pode ser colado no Excel. Não gostou? Clique em **Gerar de novo** ou escreva antes um pedido adicional. Veja os resultados anteriores com **‹ 2/3 ›** no canto superior direito; eles são descartados ao fechar o painel. Você pode arrastar o painel por qualquer área vazia, e ele fica onde você o deixar.
- **Imagem**: é comprimida automaticamente antes do envio, com no máximo 2560 pixels no lado maior. O envio acontece assim que você termina de selecionar, sem etapa para anotar ou desfocar; por isso, não inclua conteúdo confidencial.
- **Para onde vai**: a captura e o pedido vão direto para o provedor ou endereço que você configurou, sem passar por um servidor do Mousetroke. Com um serviço neste PC, como o Ollama, a captura vai apenas para ele; se você escolher um modelo na nuvem, o serviço a repassa. O custo e o uso dos dados seguem os termos do provedor; confira-os antes de enviar algo confidencial.

## Catálogo

As tabelas abaixo são geradas a partir do registro e incluem todas as 118 entradas. ✓ indica que a ação está implementada naquela plataforma; a disponibilidade ainda depende do aplicativo, do hardware e das permissões necessárias.

<!-- action-library:generated:start -->

### Navegador

| Ação / ID | Função e onde usar | Parâmetros | Windows | Mac |
|---|---|---|---|---|
| Voltar<br>`browser.back` | Funciona em navegadores web. | — | ✓ | ✓ |
| Avançar<br>`browser.forward` | Funciona em navegadores web. | — | ✓ | ✓ |
| Atualizar<br>`browser.reload` | Funciona em navegadores web. | — | ✓ | ✓ |
| Recarregar sem cache<br>`browser.hard_reload` | Funciona em navegadores web. | — | ✓ | ✓ |
| Nova aba<br>`browser.new_tab` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Fechar aba<br>`browser.close_tab` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Reabrir aba fechada<br>`browser.reopen_tab` | Funciona em navegadores web. | — | ✓ | ✓ |
| Aba anterior<br>`browser.prev_tab` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Aba seguinte<br>`browser.next_tab` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Nova janela<br>`browser.new_window` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Nova janela privativa<br>`browser.private_window` | Chrome, Edge e Safari; o Firefox usa outro atalho. | — | ✓ | ✓ |
| Focar barra de endereços<br>`browser.address_bar` | Funciona em navegadores web. | — | ✓ | ✓ |
| Localizar na página<br>`browser.find` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Adicionar página aos favoritos<br>`browser.bookmark` | Funciona em navegadores web. | — | ✓ | ✓ |
| Ampliar<br>`view.zoom_in` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Reduzir<br>`view.zoom_out` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Redefinir zoom<br>`view.zoom_reset` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |

### Edição

| Ação / ID | Função e onde usar | Parâmetros | Windows | Mac |
|---|---|---|---|---|
| Ir ao topo<br>`view.top` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Ir ao fim<br>`view.bottom` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Subir uma página<br>`view.page_up` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Descer uma página<br>`view.page_down` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Copiar<br>`edit.copy` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Recortar<br>`edit.cut` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Colar<br>`edit.paste` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Colar e Enter<br>`edit.paste_enter` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Colar como texto sem formatação<br>`edit.paste_plain` | Apps com colagem sem formatação; o atalho varia por app. | — | ✓ | ✓ |
| Selecionar tudo<br>`edit.select_all` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Desfazer<br>`edit.undo` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Refazer<br>`edit.redo` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Salvar<br>`edit.save` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Enter<br>`key.enter` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Backspace<br>`key.backspace` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Delete<br>`key.delete` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Cancelar (Esc)<br>`key.escape` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |
| Tela cheia<br>`view.fullscreen` | Navegadores, editores e outros apps compatíveis com este atalho. | — | ✓ | ✓ |

### Texto

| Ação / ID | Função e onde usar | Parâmetros | Windows | Mac |
|---|---|---|---|---|
| Inserir texto<br>`text.type` | Campos de texto; por padrão cola e restaura a área de transferência. | Texto (`text`): obrigatório<br>Método de entrada (`method`): Colar e restaurar área de transferência (`paste`) / Digitar caracteres (`type`); padrão: Colar e restaurar área de transferência<br>Espera após colar (ms) (`paste_delay_ms`): padrão: `150`; somente se Método de entrada for Colar e restaurar área de transferência | ✓ | ✓ |
| Inserir data e hora<br>`text.datetime` | Campos de texto; usa data e hora locais. | Formato de data e hora (`format`): 2026-10-24 (`date_iso`) / 2026年10月24日 (`date_local`) / 10/24/2026 (`date_us`) / 14:30 (`time`) / 2026-10-24 14:30 (`datetime`) / Personalizado (`custom`); padrão: 2026-10-24<br>Formato personalizado (`custom_format`): padrão: `YYYY-MM-DD`; somente se Formato de data e hora for Personalizado<br>Método de entrada (`method`): Colar e restaurar área de transferência (`paste`) / Digitar caracteres (`type`); padrão: Colar e restaurar área de transferência<br>Espera após colar (ms) (`paste_delay_ms`): padrão: `150`; somente se Método de entrada for Colar e restaurar área de transferência | ✓ | ✓ |
| Pesquisar na web<br>`text.search` | Usa o navegador padrão; selecione texto no app atual primeiro. Se for uma URL, ela é aberta diretamente. | Mecanismo de busca (`engine`): Bing (`bing`) / Google (`google`) / Baidu (`baidu`) / DuckDuckGo (`duckduckgo`) / Personalizado (`custom`); Baidu na interface em chinês simplificado; Google nos demais idiomas<br>URL personalizada (`url`): padrão: `https://www.google.com/search?q=%MS_SELECTED_TEXT%`; somente se Mecanismo de busca for Personalizado | ✓ | ✓ |
| Traduzir texto selecionado<br>`text.translate` | Usa o navegador padrão; selecione texto no app atual primeiro. | Serviço de tradução (`service`): Google Tradutor (`google`) / DeepL (`deepl`) / Tradutor do Bing (`bing`); padrão: Google Tradutor<br>Idioma de destino (`target_language`): Seguir idioma da interface (`ui`) / 简体中文 (`zh-CN`) / 繁體中文 (`zh-TW`) / English (`en-US`) / español (`es-ES`) / Français (`fr-FR`) / Deutsch (`de-DE`) / 日本語 (`ja-JP`) / Português (Brasil) (`pt-BR`) / Русский (`ru-RU`) / Italiano (`it-IT`) / 한국어 (`ko-KR`); padrão: Seguir idioma da interface | ✓ | ✓ |
| Abrir URL selecionada<br>`text.open_selected_url` | Usa o navegador padrão; selecione texto no app atual primeiro. | — | ✓ | ✓ |
| Copiar seleção sem formatação<br>`text.copy_plain` | Apps que copiam texto; remove a formatação da área de transferência. | — | ✓ | ✓ |

### Janelas

| Ação / ID | Função e onde usar | Parâmetros | Windows | Mac |
|---|---|---|---|---|
| Minimizar<br>`window.minimize` | Aplica-se à janela alvo do gesto. | — | ✓ | ✓<br>Requer permissão de Acessibilidade. |
| Maximizar / restaurar<br>`window.toggle_maximize` | Aplica-se à janela alvo do gesto. | — | ✓ | ✓<br>Requer permissão de Acessibilidade. |
| Maximizar<br>`window.maximize` | Aplica-se à janela alvo do gesto. | — | ✓ | ✓<br>Requer permissão de Acessibilidade. |
| Restaurar<br>`window.restore` | Aplica-se à janela alvo do gesto. | — | ✓ | ✓<br>Requer permissão de Acessibilidade. |
| Fechar janela<br>`window.close` | Aplica-se à janela alvo do gesto. | — | ✓ | ✓<br>Requer permissão de Acessibilidade. |
| Sair do aplicativo<br>`app.quit` | Aplica-se à janela alvo do gesto. | — | ✓ | ✓ |
| Encerrar processo<br>`app.kill` | Encerra o app alvo à força; dados não salvos serão perdidos. | — | ✓ | ✓ |
| Sempre visível<br>`window.toggle_topmost` | Alternar sempre no topo para a janela alvo. | — | ✓ | O macOS não permite manter janelas de outros apps sempre no topo |
| Ajustar à metade esquerda<br>`window.snap_left` | Aplica-se à janela alvo do gesto. | — | ✓ | ✓<br>Requer permissão de Acessibilidade. |
| Ajustar à metade direita<br>`window.snap_right` | Aplica-se à janela alvo do gesto. | — | ✓ | ✓<br>Requer permissão de Acessibilidade. |
| Centralizar janela<br>`window.center` | Aplica-se à janela alvo do gesto. | — | ✓ | ✓<br>Requer permissão de Acessibilidade. |
| Mover para a próxima tela<br>`window.next_monitor` | Aplica-se à janela alvo do gesto. | — | ✓ | ✓<br>Requer permissão de Acessibilidade. |
| Mover para a tela anterior<br>`window.prev_monitor` | Aplica-se à janela alvo do gesto. | — | ✓ | ✓<br>Requer permissão de Acessibilidade. |
| Ocultar aplicativo atual<br>`app.hide` | Ocultar o aplicativo atual. | — | Esta ação só é compatível com macOS. | ✓ |

### Área de trabalho e sistema

| Ação / ID | Função e onde usar | Parâmetros | Windows | Mac |
|---|---|---|---|---|
| Trocar de aplicativo<br>`desktop.switch_app` | Ação do sistema; parte do comportamento depende dos atalhos configurados. | — | ✓ | ✓ |
| Visão de Tarefas / Mission Control<br>`desktop.task_view` | Ação do sistema; parte do comportamento depende dos atalhos configurados. | — | ✓ | ✓ |
| Mostrar a área de trabalho<br>`desktop.show` | Ação do sistema; parte do comportamento depende dos atalhos configurados. | — | ✓ | ✓ |
| Área de trabalho virtual anterior<br>`desktop.prev` | Ação do sistema; parte do comportamento depende dos atalhos configurados. | — | ✓ | ✓ |
| Área de trabalho virtual seguinte<br>`desktop.next` | Ação do sistema; parte do comportamento depende dos atalhos configurados. | — | ✓ | ✓ |
| Menu Iniciar / Spotlight<br>`desktop.launcher` | Ação do sistema; parte do comportamento depende dos atalhos configurados. | — | ✓ | ✓ |
| Abrir gerenciador de arquivos<br>`desktop.files` | Ação do sistema; parte do comportamento depende dos atalhos configurados. | — | ✓ | ✓ |
| Histórico da área de transferência<br>`desktop.clipboard_history` | Abrir o histórico da área de transferência. | — | ✓ | Esta ação ainda não está disponível. |
| Emojis e símbolos<br>`desktop.emoji` | Ação do sistema; parte do comportamento depende dos atalhos configurados. | — | ✓ | ✓ |
| Central de notificações<br>`desktop.notifications` | Abrir a Central de Notificações. | — | ✓ | Esta ação só é compatível com Windows. |
| Bloquear tela<br>`system.lock` | Ação do sistema; parte do comportamento depende dos atalhos configurados. | — | ✓ | ✓ |
| Gerenciador de Tarefas / Monitor de Atividade<br>`system.task_manager` | Ação do sistema; parte do comportamento depende dos atalhos configurados. | — | ✓ | ✓ |
| Janela Forçar Encerrar<br>`system.force_quit_dialog` | Abrir o diálogo Forçar Encerrar. | — | Esta ação só é compatível com macOS. | ✓ |
| Configurações do sistema<br>`system.settings` | Ação do sistema; parte do comportamento depende dos atalhos configurados. | — | ✓ | ✓ |
| Calculadora<br>`system.calculator` | Ação do sistema; parte do comportamento depende dos atalhos configurados. | — | ✓ | ✓ |
| Desligar tela<br>`system.display_off` | Ação do sistema; parte do comportamento depende dos atalhos configurados. | — | ✓ | ✓ |
| Suspender<br>`system.sleep` | Ação do sistema; parte do comportamento depende dos atalhos configurados. | — | ✓ | ✓ |

### Capturas de tela

| Ação / ID | Função e onde usar | Parâmetros | Windows | Mac |
|---|---|---|---|---|
| Capturar e anotar<br>`capture.snip` | Selecione uma área ou janela, desenhe, desfoque ou capture cores e depois copie ou salve. | Área a capturar (`selection`): Selecionar (`snip_manual`) / Área do gesto (`snip_gesture`); padrão: Selecionar<br>Após capturar (`result`): Anotar (`snip_edit`) / Copiar direto (`snip_copy`); padrão: Anotar<br>Pasta de salvamento rápido (`folder`): opcional; somente se Após capturar for Anotar | ✓ | ✓<br>A gravação de tela permite capturar a área selecionada. O reconhecimento integrado é local. Somente ao escolher a IA a captura da área é enviada ao serviço configurado. Não é necessário reiniciar. |
| Capturar e fixar na tela<br>`capture.pin` | A imagem capturada fica à frente das janelas para você consultar. | Área a capturar (`selection`): Área do gesto (`pin_gesture`) / Selecionar (`snip_manual`); padrão: Área do gesto | ✓ | ✓<br>A gravação de tela permite capturar a área selecionada. O reconhecimento integrado é local. Somente ao escolher a IA a captura da área é enviada ao serviço configurado. Não é necessário reiniciar. |
| Capturar e reconhecer texto<br>`capture.ocr` | Lê o texto de imagens e vídeos para copiar, traduzir ou pesquisar. | Área a ler (`selection`): Área do gesto (`ocr_gesture`) / Ajustar antes (`snip_gesture`) / Selecionar (`snip_manual`); padrão: Área do gesto<br>Após reconhecer (`result`): Mostrar painel (`ocr_panel`) / Copiar direto (`ocr_copy`); padrão: Mostrar painel<br>Mecanismo de OCR (`engine`): Automático (`ocr_auto`) / WeChat (`ocr_wechat`) / Integrado ao Windows (`ocr_system`) / Modelo de IA (`ocr_llm`); padrão: Automático<br>Serviço de tradução (`service`): Google Tradutor (`google`) / DeepL (`deepl`) / Tradutor do Bing (`bing`); padrão: Google Tradutor; somente se Após reconhecer for Mostrar painel<br>Idioma de destino (`target_language`): Seguir idioma da interface (`ui`) / 简体中文 (`zh-CN`) / 繁體中文 (`zh-TW`) / English (`en-US`) / español (`es-ES`) / Français (`fr-FR`) / Deutsch (`de-DE`) / 日本語 (`ja-JP`) / Português (Brasil) (`pt-BR`) / Русский (`ru-RU`) / Italiano (`it-IT`) / 한국어 (`ko-KR`); padrão: Seguir idioma da interface; somente se Após reconhecer for Mostrar painel<br>Mecanismo de busca (`search_engine`): Bing (`bing`) / Google (`google`) / Baidu (`baidu`) / DuckDuckGo (`duckduckgo`); Baidu na interface em chinês simplificado; Google nos demais idiomas; somente se Após reconhecer for Mostrar painel | ✓ | ✓<br>Requer a permissão de gravação de tela, porque o reconhecimento de texto começa com uma captura da tela. O macOS pede a permissão no primeiro uso. Depois de permitir, basta circular o texto novamente, sem reiniciar. Sem a permissão, nada é capturado nem lido. |
| Capturar e enviar à IA<br>`capture.llm` | Um modelo de IA explica, resume, traduz ou extrai uma tabela. | O que fazer (`task`): Explicar (`llm_explain`) / Resumir (`llm_summarize`) / Traduzir (`llm_translate`) / Extrair tabela (`llm_table`) / Resolver (`llm_solve`); padrão: Explicar<br>Instruções (`prompt`): opcional<br>Área a capturar (`selection`): Área do gesto (`snip_gesture`) / Selecionar (`snip_manual`); padrão: Área do gesto<br>Ao concluir (`result`): Mostrar painel (`ocr_panel`) / Copiar direto (`ocr_copy`); padrão: Mostrar painel | ✓ | ✓<br>Requer a permissão de gravação de tela, porque o reconhecimento de texto começa com uma captura da tela. O macOS pede a permissão no primeiro uso. Depois de permitir, basta circular o texto novamente, sem reiniciar. Sem a permissão, nada é capturado nem lido. |
| Captura do sistema<br>`capture.region` | Selecione uma área com a ferramenta do sistema. | — | ✓ | ✓ |
| Captura do sistema em tela cheia<br>`capture.screen` | Salva a tela inteira como imagem, sem selecionar nada. | — | ✓ | ✓ |
| Abrir a ferramenta de captura do sistema<br>`capture.tool` | Para capturas com atraso e gravação de tela. | — | ✓<br>A gravação requer o Windows 11. | ✓ |

### Mídia

| Ação / ID | Função e onde usar | Parâmetros | Windows | Mac |
|---|---|---|---|---|
| Reproduzir / pausar<br>`media.play_pause` | Teclas de mídia do sistema; exige suporte do player. | — | ✓ | ✓ |
| Faixa anterior<br>`media.previous` | Teclas de mídia do sistema; exige suporte do player. | — | ✓ | ✓ |
| Faixa seguinte<br>`media.next` | Teclas de mídia do sistema; exige suporte do player. | — | ✓ | ✓ |
| Aumentar volume<br>`media.volume_up` | Teclas de mídia do sistema; exige suporte do player. | Passo por ação (%) (`step`): padrão: `2` | ✓ | ✓ |
| Diminuir volume<br>`media.volume_down` | Teclas de mídia do sistema; exige suporte do player. | Passo por ação (%) (`step`): padrão: `2` | ✓ | ✓ |
| Sem som<br>`media.mute` | Teclas de mídia do sistema; exige suporte do player. | — | ✓ | ✓ |
| Definir volume<br>`media.set_volume` | Define o volume de saída do sistema para um valor fixo. | Volume (%) (`level`): padrão: `50` | ✓ | ✓ |
| Aumentar brilho<br>`display.brightness_up` | Brilho do sistema; depende da tela e do driver. | Passo por ação (%) (`step`): padrão: `10` | ✓ | ✓ |
| Diminuir brilho<br>`display.brightness_down` | Brilho do sistema; depende da tela e do driver. | Passo por ação (%) (`step`): padrão: `10` | ✓ | ✓ |
| Aumentar contraste<br>`display.contrast_up` | Aumenta o contraste do monitor onde está o mouse; só funciona em monitores externos com DDC/CI, não na tela integrada de notebooks. | Passo por ação (%) (`step`): padrão: `10` | ✓ | Esta ação só é compatível com Windows. |
| Diminuir contraste<br>`display.contrast_down` | Diminui o contraste do monitor onde está o mouse; só funciona em monitores externos com DDC/CI, não na tela integrada de notebooks. | Passo por ação (%) (`step`): padrão: `10` | ✓ | Esta ação só é compatível com Windows. |
| Aumentar volume do aplicativo<br>`media.app_volume_up` | Aumenta o volume de um único aplicativo (o item dele no mixer de volume) sem alterar o volume do sistema. Pode agir no aplicativo do gesto ou em um aplicativo específico tocando em segundo plano. | Qual aplicativo (`target`): Aplicativo do gesto (`current_app`) / Aplicativo escolhido (`chosen_app`); padrão: Aplicativo do gesto<br>Aplicativo (`app`): obrigatório; somente se Qual aplicativo for Aplicativo escolhido<br>Passo por ação (%) (`step`): padrão: `10` | ✓ | Esta ação ainda não está disponível. |
| Diminuir volume do aplicativo<br>`media.app_volume_down` | Diminui o volume de um único aplicativo (o item dele no mixer de volume) sem alterar o volume do sistema. Pode agir no aplicativo do gesto ou em um aplicativo específico tocando em segundo plano. | Qual aplicativo (`target`): Aplicativo do gesto (`current_app`) / Aplicativo escolhido (`chosen_app`); padrão: Aplicativo do gesto<br>Aplicativo (`app`): obrigatório; somente se Qual aplicativo for Aplicativo escolhido<br>Passo por ação (%) (`step`): padrão: `10` | ✓ | Esta ação ainda não está disponível. |
| Definir volume do aplicativo<br>`media.app_set_volume` | Define o volume de um único aplicativo com um valor fixo, sem alterar o volume do sistema. | Qual aplicativo (`target`): Aplicativo do gesto (`current_app`) / Aplicativo escolhido (`chosen_app`); padrão: Aplicativo do gesto<br>Aplicativo (`app`): obrigatório; somente se Qual aplicativo for Aplicativo escolhido<br>Volume (%) (`level`): padrão: `50` | ✓ | Esta ação ainda não está disponível. |
| Alternar som do aplicativo<br>`media.app_mute` | Silencia um aplicativo; executar de novo reativa o som. Os outros aplicativos não são afetados. | Qual aplicativo (`target`): Aplicativo do gesto (`current_app`) / Aplicativo escolhido (`chosen_app`); padrão: Aplicativo do gesto<br>Aplicativo (`app`): obrigatório; somente se Qual aplicativo for Aplicativo escolhido | ✓ | Esta ação só é compatível com Windows. |
| Aumentar volume do microfone<br>`media.mic_volume_up` | Aumenta o volume do dispositivo de gravação padrão do sistema. | Passo por ação (%) (`step`): padrão: `10` | ✓ | ✓ |
| Diminuir volume do microfone<br>`media.mic_volume_down` | Diminui o volume do dispositivo de gravação padrão do sistema. | Passo por ação (%) (`step`): padrão: `10` | ✓ | ✓ |
| Definir volume do microfone<br>`media.mic_set_volume` | Define o volume do dispositivo de gravação padrão do sistema com um valor fixo. | Volume (%) (`level`): padrão: `50` | ✓ | ✓ |
| Alternar som do microfone<br>`media.mic_mute` | Silencia o microfone; executar de novo reativa o som. | Restaurar para (%) ao reativar o som (`restore`): padrão: `50` | ✓<br>O Windows usa o botão de silêncio do microfone do sistema e não altera o volume, então o valor de restauração abaixo não é usado. | ✓<br>Se o dispositivo de entrada tiver um botão de silêncio próprio, ele é alternado e o volume não muda. Em dispositivos sem esse botão, ao silenciar o volume de entrada vai para 0 e o volume anterior é guardado, e ao reativar ele é restaurado; se não houver volume guardado (por exemplo, o Mousetroke foi reiniciado), usa-se o valor definido abaixo. |

### Abrir

| Ação / ID | Função e onde usar | Parâmetros | Windows | Mac |
|---|---|---|---|---|
| Abrir site<br>`open.website` | Abre a URL indicada no navegador padrão. | URL (`url`): padrão: `https://mousetroke.com/` | ✓ | ✓ |
| Abrir pasta<br>`open.folder` | Abre o caminho indicado com o app padrão do sistema. | Caminho (`path`): obrigatório | ✓ | ✓ |
| Abrir arquivo<br>`open.file` | Abre o caminho indicado com o app padrão do sistema. | Caminho (`path`): obrigatório | ✓ | ✓ |
| Abrir ou alternar para aplicativo<br>`open.app` | Abre o app ou ativa sua janela existente. | Aplicativo (`app`): obrigatório<br>Executar como administrador (`elevate`): padrão: `false`; somente Windows; se ativado, sempre inicia uma nova instância como administrador em vez de alternar para uma janela aberta | ✓ | ✓ |

### Diversão

| Ação / ID | Função e onde usar | Parâmetros | Windows | Mac |
|---|---|---|---|---|
| Fogos de artifício<br>`fun.fireworks` | Solta fogos de artifício na tela do cursor, cerca de 4 segundos. | — | ✓ | ✓ |
| Confete<br>`fun.confetti` | Jatos de confete saem dos dois cantos de baixo, cerca de 4 segundos. | — | ✓ | ✓ |
| Jogar uma bomba<br>`fun.bomb` | Joga uma bomba que estilhaça a tela, cerca de 5 segundos. | — | ✓ | ✓<br>No Mac a tela não é capturada, então a própria área de trabalho não se parte nem se deforma. |
| Chuva de dinheiro<br>`fun.money_rain` | Envelopes vermelhos e moedas de ouro caem do céu, cerca de 4 segundos. | — | ✓ | ✓ |
| Corações<br>`fun.hearts` | Uma sequência de corações sobe do cursor, cerca de 4 segundos. | — | ✓ | ✓ |
| Buraco negro<br>`fun.black_hole` | Um buraco negro no cursor engole a tela e depois a cospe de volta, cerca de 3 segundos. | — | ✓ | ✓<br>No Mac a tela não é capturada, então a própria área de trabalho não se parte nem se deforma. |
| Neve<br>`fun.snow` | A neve cai pela tela, cerca de 10 segundos. | — | ✓ | ✓ |
| Tela trincada<br>`fun.crack` | A tela trinca no cursor e depois se recompõe, cerca de 3 segundos. | — | ✓ | ✓ |
| Chuva de meteoros<br>`fun.meteors` | A tela escurece e alguns meteoros cruzam o céu, cerca de 5 segundos. | — | ✓ | ✓ |

### Mousetroke

| Ação / ID | Função e onde usar | Parâmetros | Windows | Mac |
|---|---|---|---|---|
| Pausar / retomar gestos<br>`mousetroke.toggle_pause` | Pausa ou retoma o reconhecimento de gestos no Mousetroke. | — | ✓ | ✓ |
| Abrir configurações<br>`mousetroke.settings` | Abre as configurações do Mousetroke. | — | ✓ | ✓ |
| Mostrar lista de gestos<br>`mousetroke.cheatsheet` | Lista os gestos do app atual junto ao cursor; escolha um para executá-lo. | — | ✓ | ✓ |
| Desativar gestos neste aplicativo<br>`mousetroke.disable_here` | Interrompe todos os gestos no aplicativo sob o ponteiro. Para desfazer, encontre o aplicativo nas configurações e ative os gestos novamente. | — | ✓ | ✓ |
| Mostrar/ocultar botão flutuante<br>`mousetroke.floater_toggle` | Mostra ou oculta o botão flutuante dos recursos experimentais. Ocultar é temporário; ele volta após reiniciar. | — | ✓ | Esta ação só é compatível com Windows. |
| Mostrar botão flutuante<br>`mousetroke.floater_show` | Mostra o botão flutuante dos recursos experimentais. | — | ✓ | Esta ação só é compatível com Windows. |
| Ocultar botão flutuante<br>`mousetroke.floater_hide` | Oculta temporariamente o botão flutuante dos recursos experimentais; ele volta após reiniciar. | — | ✓ | Esta ação só é compatível com Windows. |

<!-- action-library:generated:end -->

Depois de alterar o registro ou as traduções, defina `UPDATE_ACTION_DOCS=1` e execute `cargo test -p mousetroke-core --test action_docs` para atualizar os catálogos dos dez idiomas. Execute o mesmo comando sem essa variável para verificar se as tabelas salvas no repositório estão atualizadas.
