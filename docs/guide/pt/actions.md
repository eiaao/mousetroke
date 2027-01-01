---
title: "Ações"
description: "Escolha uma ação predefinida na biblioteca ou edite teclas, janelas, aplicativos, URLs, comandos, menus e Lua nas ações avançadas."
order: 5
---

# Ações

Selecione ou crie um gesto e clique em **Escolher ação** em **Ação**. Pesquise o que quer fazer ou explore uma categoria, preencha os parâmetros necessários e clique em **Usar esta ação**. A [biblioteca de ações](action-library.md) lista todas as ações predefinidas e a disponibilidade no Windows e no Mac, incluindo texto literal, data e hora, disposição de janelas e energia. A categoria **Diversão** reúne animações em tela cheia, como fogos de artifício, uma bomba ou chuva de dinheiro; elas só são exibidas sobre a tela e não afetam nenhuma janela. Selecione uma e clique em **Testar** para visualizar.

As ações existentes mostram **Trocar**. As ações predefinidas que correspondem a uma ação avançada editável também oferecem **Converter em ação avançada**; as nativas explicam por que a conversão não está disponível. **Enviar um atalho…**, no topo do seletor, grava uma combinação de teclas na hora; a categoria **Avançadas** abre comandos, Lua e menus. Os editores abaixo continuam disponíveis, inclusive por **Alterar tipo de ação**.

**Linux · Capturar e anotar** — Na tela do gesto, arraste para selecionar uma área, clique em uma janela ou use a área do gesto. Copie diretamente ou faça anotações, aplique mosaico e capture cores antes de copiar ou salvar em PNG. A captura requer `kde-spectacle` e “Salvar como” requer `kdialog`. Não é possível fixar a captura.

**Linux · Capturar e reconhecer texto / Capturar e enviar à IA** — Circule uma área ou arraste um retângulo para copiar o texto ou exibi-lo em um painel. Só as ações com modelo enviam a seleção ao serviço configurado. A carteira do KDE guarda a chave. Pacotes para capturas de tela e reconhecimento local

`sudo apt install kde-spectacle tesseract-ocr tesseract-ocr-eng tesseract-ocr-por`

## Enviar teclas

Para criar esta ação, clique em **Enviar um atalho…** no topo do seletor, grave ou digite uma combinação e clique em **Usar esta ação**; depois edite-a aqui. Digite uma [sequência de teclas](key-sequences.md), ou clique em **Gravar**, pressione o atalho e clique em **Concluir**. Por exemplo, `^c` copia no Windows; `#c` copia no Mac. A **Ajuda de sintaxe** abre o guia de sintaxe.

Antes de enviar, o Mousetroke ativa a janela que estava sob o cursor quando o gesto começou (no Mac, também a traz para a frente), e as teclas vão para ela, não para o aplicativo com o foco. A exceção são os gestos nas bordas da tela: as teclas deles vão para o aplicativo em primeiro plano. Para inserir texto literal, escolha **Inserir texto** na [biblioteca de ações](action-library.md), ou use a [entrada em modo texto](key-sequences.md#texto-e-escape) por meio do Lua.

## Ações de janela

Escolha uma operação, aplicada ao alvo do gesto:

| Operação | Comportamento |
|---|---|
| Minimizar | Minimiza a janela. |
| Maximizar / restaurar | Alterna entre maximizada e o tamanho restaurado. |
| Fechar | Pede para a janela fechar. |
| Sempre visível / desativar | Alterna o sempre no topo no Windows; sem suporte e desativado no editor do Mac. |

O controle de janelas do Mac usa a Acessibilidade. **Maximizar / restaurar** pressiona o botão de zoom do aplicativo, então o tamanho resultante segue o comportamento dele; não pede tela cheia nativa e ignora janelas já minimizadas. Os aplicativos podem diferir em quais operações de janela expõem.

## Abrir um aplicativo

**Aplicativo** aceita um executável no Windows; **Procurar…** o seleciona. No Mac, use um ID de bundle como `com.apple.Safari`, um caminho `.app` ou um caminho de executável. **Argumentos** é opcional. No Mac, os argumentos são divididos com tratamento de aspas; use caminhos completos para executáveis de linha de comando.

**Se já estiver aberto** oferece **Trocar para ele** ou **Abrir outro**. O Windows também oferece **Executar como administrador**. O Mac não suporta elevação nem opções de inicialização com filtro de janela. Não há campos de classe/título/regex no editor de ações atual.

## Abrir uma URL

Preencha a **URL** e, opcionalmente, o **Navegador**. Deixe o Navegador vazio para o navegador padrão. O Windows aceita um executável de navegador; o Mac aceita um ID de bundle ou caminho de aplicativo do navegador. Os botões **Inserir** adicionam o texto selecionado, o texto da área de transferência, o nome do aplicativo, o ID do processo ou espaços reservados do título da janela.

Para a pesquisa na web com o texto selecionado, defina a URL como:

```text
https://www.google.com/search?q=%MS_SELECTED_TEXT%
```

Selecione um texto em um aplicativo e execute o gesto. O texto é codificado para URL dentro do modelo; os modelos de pesquisa e tradução continuam usando o serviço escolhido mesmo quando a seleção é um endereço. O Mousetroke só abre diretamente os endereços selecionados que começam com `http://`, `https://` ou `www.` quando o campo URL contém apenas `%MS_SELECTED_TEXT%`; `www.` recebe o prefixo `https://`. Endereços com terminações comuns, como `github.com/eiaao`, são reconhecidos sem prefixo. A ação integrada “Pesquisar na web” também abre diretamente um endereço selecionado em vez de pesquisá-lo.

## Executar um comando

Digite o comando na área de texto. **Inserir** adiciona variáveis. O Windows o executa por um `cmd.exe /C` oculto; o Mac usa `/bin/zsh -c`. Esta é uma sintaxe de shell, então cite os argumentos corretamente. O texto substituído não recebe escape de shell; evite alimentar comandos com texto selecionado não confiável.

Por exemplo, o comando do Windows a seguir abre o Gerenciador de Tarefas:

```text
taskmgr.exe
```

No Mac, use **Abrir um aplicativo** com `com.apple.ActivityMonitor`.

## Mídia e sistema

O editor oferece **Reproduzir / pausar**, **Faixa seguinte**, **Faixa anterior**, **Aumentar volume**, **Diminuir volume**, **Sem som**, **Aumentar brilho** e **Diminuir brilho**.

O brilho no Windows ajusta por padrão em 10 pontos percentuais usando DDC/CI com fallback WMI. Para mudar o passo (de 1 a 50), use **Aumentar brilho** ou **Diminuir brilho** da [biblioteca de ações](action-library.md). O brilho no Mac envia as teclas de brilho da tela integrada; DDC/CI externo não é suportado. No Mac, as funções de brilho do Lua podem ler e ajustar a tela integrada. Veja [bordas da tela](screen-edges.md).

## Mostrar um menu

Clique em **+ Adicionar item de menu**, digite o **Nome do item de menu** e escolha uma ação dentro de cada item. Clique na seta à frente de um item, ou na ação abaixo do nome, para expandi-lo ou recolhê-lo; itens novos são expandidos automaticamente. Use **Mover para cima**, **Mover para baixo** e **Excluir o item de menu** para organizá-lo. O menu aparece na posição do gesto. O editor não expõe um campo de número de colunas e não oferece outro tipo de menu dentro de um item. O Mac e o Linux suportam uma única coluna; configurações multicoluna são marcadas como sem suporte.

Clique no ícone de um item para alterá-lo ou ocultá-lo. Use separadores para agrupar itens. Os itens sem ação aparecem em cinza. No Windows e no Linux, ajuste o estilo e o tamanho nas preferências. No Mac, o menu é o do sistema. Ao abrir as configurações, o aplicativo solicita os ícones ausentes ou vencidos aos sites usando apenas o domínio de cada URL. O site pode ver seu endereço IP e a hora da solicitação.

## Script Lua

Cole um script completo que defina `ms_action`. O editor aponta para as [noções básicas de Lua](lua-basics.md), a [referência da API](lua-api.md) e os [exemplos](lua-examples.md). A área de texto aceita Tab como dois espaços.

<a id="variables"></a>

## Variáveis

Use estes espaços reservados em **Abrir uma URL → URL**, **Executar um comando** e **Abrir um aplicativo → Aplicativo / Argumentos**. Eles não são expandidos em strings de envio de teclas, código-fonte Lua, nomes de menu ou Navegador.

| Variável | Valor |
|---|---|
| `%MS_SELECTED_TEXT%` | Seleção capturada quando a ação precisa dela; vazia se indisponível. |
| `%MS_CLIPBOARD_TEXT%` | Texto atual da área de transferência, capturado sob demanda. |
| `%MS_PID%` | ID do processo alvo. |
| `%MS_EXE%` | Identidade do executável alvo: caminho no Windows; ID de bundle ou caminho de executável no Mac. |
| `%MS_APP_NAME%` | Parte do nome de arquivo da identidade, que pode ser um ID de bundle no Mac. |
| `%MS_WID%` | Identificador de janela da plataforma como texto decimal. |
| `%MS_WIN_NAME%` | Título da janela alvo; o Mac o obtém pela Acessibilidade quando necessário. |
| `%MS_MOUSE_X%`, `%MS_MOUSE_Y%` | Coordenadas de tela no início do gesto. |
| `%MS_MOUSE_Y_FLIP%` | Coordenada inferior da tela virtual menos a coordenada Y do início do gesto. |
| `%MS_GESTURE_LEFT%`, `%MS_GESTURE_TOP%`, `%MS_GESTURE_RIGHT%`, `%MS_GESTURE_BOTTOM%` | Coordenadas de tela esquerda, superior, direita e inferior da caixa delimitadora do traço do gesto (direita e inferior inclusas); definidas apenas quando um gesto é executado. |
| `%MS_TARGET_MODE%` | Sempre `UnderCursor`; mantido para scripts antigos. |

Variáveis de alvo indisponíveis podem estar ausentes; espaços reservados desconhecidos permanecem inalterados. Somente o texto selecionado recebe codificação automática de URL em um modelo de URL. As demais substituições são inseridas como estão. O Lua usa os [argumentos de entrada](lua-basics.md#argumentos-de-entrada) e as funções de `ms` em vez da expansão de espaços reservados.
