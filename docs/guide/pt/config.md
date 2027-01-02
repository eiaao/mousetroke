---
title: "Configuração, backup e atualizações"
description: "Encontre a configuração e os logs do Mousetroke, exporte e restaure as configurações, recarregue alterações, atualize o aplicativo ou desinstale-o."
order: 11
---

# Configuração, backup e atualizações

## Locais dos arquivos

| Arquivo | Windows | Mac |
|---|---|---|
| Configuração | `%APPDATA%\mousetroke\config.json` | `~/Library/Application Support/mousetroke/config.json` |
| Log do tempo de execução | `%APPDATA%\mousetroke\mousetroke.log` | `~/Library/Logs/mousetroke/mousetroke.log` |

Os logs são rotacionados para `mousetroke.log.old` após exceder 1 MB. **Sobre → Locais dos arquivos** exibe os caminhos reais. **Abrir pasta** abre o diretório de configuração; **Abrir log** abre o log do tempo de execução e **Exportar diagnóstico** salva a versão, o sistema, um resumo das configurações e o log recente em um único arquivo ao lado do log e o copia para a área de transferência, para anexar ao relatar um problema. Em **Importar e exportar**, **Mostrar no Explorador de Arquivos** no Windows ou **Mostrar no Finder** no Mac revela a configuração.

## Edição portátil (Windows)

Se você quer manter o programa e os dados juntos (em um pen drive ou em uma pasta sincronizada, ou sem gravar em `%APPDATA%`), baixe [`mousetroke-portable.zip`](https://github.com/eiaao/mousetroke/releases/latest/download/mousetroke-portable.zip) e extraia em uma pasta com permissão de gravação. Além de `mousetroke.exe`, o arquivo contém um modelo, `mousetroke.ini.sample`. Na primeira inicialização, o programa o copia para `mousetroke.ini`:

```ini
[mousetroke]
edition=portable
data=data
```

Quando o `mousetroke.ini` está ao lado do `mousetroke.exe` e contém `edition=portable`, a configuração, as estatísticas, o log do tempo de execução, o estado das atualizações e o cache da janela de configurações ficam na pasta `data` ao lado do exe. `data=` pode ser alterado para um caminho relativo à pasta do exe ou para um caminho absoluto (por exemplo, `D:\Sync\mousetroke`). **Sobre** mostra **Portátil** depois do número da versão, e **Locais dos arquivos** mostra os caminhos reais.

- A atualização automática substitui apenas o `mousetroke.exe`; o `mousetroke.ini` e os seus dados não são afetados. Extrair um arquivo mais novo sobre a pasta substitui apenas o modelo, não o seu `mousetroke.ini` editado. Faça as alterações no `mousetroke.ini`, não no modelo.
- A pasta precisa permitir gravação. Em um local protegido como `C:\Program Files`, os dados não podem ser salvos e a atualização automática falha.
- Ativar **Ativar os gestos junto com o Windows** continua gravando uma entrada de inicialização no registro, e a primeira notificação do sistema registra o nome do aplicativo de que as notificações precisam. Ambos valem para o usuário atual e não exigem direitos de administrador.
- Para trocar da edição normal para a portátil, primeiro use **Sair** pela área de notificação para encerrar o Mousetroke e feche as configurações; depois copie os arquivos de `%APPDATA%\mousetroke` para a pasta `data`, ou inicie a edição portátil e use **Importar e exportar**. Exclua o `mousetroke.ini` e o `mousetroke.ini.sample` para voltar à edição normal (se você excluir apenas o `mousetroke.ini`, ele é recriado a partir do modelo na próxima inicialização). Depois de alterar ou excluir o `mousetroke.ini`, saia do Mousetroke, feche as configurações e inicie-o novamente para que a mudança tenha efeito.
- Se a pasta for sincronizada entre vários computadores (por exemplo, com o Syncthing), adicione também `local=%LOCALAPPDATA%\mousetroke` ao `mousetroke.ini`. As estatísticas, o log, o estado de atualização e o cache da janela de configurações ficam então em cada computador; só `mousetroke.exe`, `mousetroke.ini` e `config.json` são compartilhados. Em um computador novo, basta iniciar o `mousetroke.exe` da pasta sincronizada. `%VARIÁVEIS%` são expandidas; se uma variável não existir, `local=` é ignorado. Mesmo assim, altere as configurações em um computador por vez.
- Não deixe o Mousetroke de dois computadores usar os mesmos dados ao mesmo tempo (por exemplo, a mesma pasta `data` em uma unidade sincronizada); as configurações salvas depois sobrescrevem as anteriores.

## Configuração da pausa em tela cheia

`settings.pause_on_fullscreen` é booleano, com padrão `true`. O campo `fullscreen_policy` no escopo do aplicativo aceita `"inherit"` (padrão, seguir ajuste global), `"allow"` (manter ativos) ou `"pause"` (pausar em tela cheia). Ambos se aplicam a gestos do mouse e gatilhos de borda. Campos ausentes preservam o comportamento anterior.

`disabled_buttons`, no escopo de um aplicativo ou grupo, lista os botões do mouse que vão direto para o aplicativo: `"right"`, `"middle"`, `"x1"` e `"x2"`. Por padrão, fica vazio. A versão 0.4.14 e as anteriores o ignoram e o removem ao salvar a configuração.

`settings.scribble_bomb` é booleano, com padrão `true`: quando um gesto passa de 50 segmentos e é cancelado, uma bomba é jogada no cursor (no máximo uma vez a cada 30 segundos e nunca com um aplicativo em tela cheia em primeiro plano).

`settings.stall_cancel_ms` é um tempo em milissegundos, com padrão `10000`: depois que o rastro aparece, ficar parado por esse tempo cancela o gesto. Nas preferências, a opção é **Pausa no meio do gesto até cancelar**. Com `0`, fica desativado; isso só pode ser feito no arquivo de configuração.

`settings.mac_reverse_wheel` é booleano, com padrão `false`, e só tem efeito no macOS: inverte a rolagem vertical das rodas de mouse comuns e também os gestos com a roda; o trackpad e o Magic Mouse não mudam. Nas preferências, a opção é **Inverter a direção da roda do mouse**.

`settings.trail.glow` é booleano, com padrão `true`, e não tem efeito no Mac: com `false`, o brilho em volta do rastro some e é desenhada apenas uma linha lisa na espessura configurada. Nas preferências, a opção é **Aparência → Rastro → Brilho**.

`settings.trail.gray_unmatched` é booleano, com padrão `false`: com `true`, o rastro fica cinza enquanto não corresponde a um gesto e volta à cor configurada quando corresponde. Nas preferências, a opção é **Aparência → Rastro → Cinza até reconhecer**.

`settings.trail.gradient` faz o rastro mudar de cor ao longo do percurso: `"rainbow"` (arco-íris) ou `"duo"` (duas cores); se faltar ou tiver outro valor, o rastro tem uma só cor. Com duas cores, vai de `color_normal` a `settings.trail.color_end` (`#RRGGBB`, padrão `#FF4D8D`) e volta, em ciclo; a opacidade vem de `color_normal`. Nas preferências, fica em **Aparência → Rastro → Cor**. As versões 0.4.14 e anteriores ignoram os dois campos e os descartam ao salvar a configuração.

`settings.label.background` é a cor de fundo das setas, do nome do gesto e de outros avisos, no formato `#RRGGBBAA` (padrão `#14181CC8`). Os dois últimos dígitos são a opacidade: `00` significa sem fundo e, abaixo de 50%, o texto ganha um contorno. Nas preferências, fica em **Aparência → Nome do gesto → Fundo**. As versões 0.4.18 e anteriores ignoram este campo e o descartam ao salvar a configuração.

`settings.label.outline` é um booleano, padrão `true`: com `false`, o texto nunca ganha contorno, por mais fraco que seja o fundo. Nas preferências, fica em **Aparência → Nome do gesto → Fundo → Contorno do texto**. As versões 0.4.18 e anteriores ignoram este campo e o descartam ao salvar a configuração.

## Exportar, importar e restaurar

Em **Importar e exportar → Arquivo de configuração do Mousetroke**, clique em **Exportar…** e salve um backup JSON.

**Importar…** serve para configurações que outras pessoas compartilham. Ele abre uma prévia que lista os gestos do arquivo por aplicativo; os que você marcar são mesclados com a sua configuração atual, e, por padrão, nada do que você já tem é substituído. Gestos que executam comandos ou scripts, ou abrem programas, são importados desativados, com “(revisar)” depois do nome, para que você os confira antes de ativá-los. Gestos com o mesmo desenho de um já ativado no mesmo lugar não são importados por padrão; se você marcar um, ele substitui o gesto existente. As preferências só são importadas se você marcar essa opção, e mesmo assim este computador mantém a própria conta de sincronização e o idioma.

**Restaurar de um backup…** substitui toda a configuração atual, incluindo as preferências, por um backup que você exportou. A conta de sincronização deste computador é mantida. Você pode desfazer uma importação ou restauração com Ctrl+Z no Windows ou ⌘+Z no Mac enquanto as configurações estiverem abertas.

Antes de editar o JSON manualmente, exporte um backup. Para uma restauração direta, encerre o motor e feche as configurações, substitua `config.json` pelo backup e reabra o Mousetroke. Manter as configurações fechadas evita que o salvamento automático delas sobrescreva o arquivo restaurado.

## Importar do StrokesPlus.net

Disponível somente no Windows.

Em **Importar e exportar → Importar do StrokesPlus.net**, clique em **Escolher arquivo e visualizar…** e escolha o arquivo de configurações do StrokesPlus.net, `StrokesPlus.net.json`, para abrir a página de importação. As ações são agrupadas por aplicativo; cada linha mostra o desenho, a ação convertida e quantas vezes foi usada no StrokesPlus.net. Clique em uma linha para ver as etapas ou o script originais. As ações são divididas em três abas:

- **Pronto**: é convertido por completo. As ações ativadas e já usadas no StrokesPlus.net vêm selecionadas por padrão.
- **Revisar**: é convertido, mas pode não se comportar exatamente igual; por exemplo, um clique agora acontece na posição atual do ponteiro. Ações cujo desenho coincide com o de um gesto existente ou de outro gesto importado também ficam aqui. Esses itens são importados desativados, com “(revisar)” depois do nome; confira-os e depois ative-os.
- **Ignorados**: não é importado, agrupado por motivo. Isso inclui scripts JavaScript alterados ou escritos por você (só os scripts não alterados que acompanham o StrokesPlus.net são convertidos), ações que misturam operações de janela ou aplicativo com outras etapas, atalhos independentes, expansões de texto, macros, ações de evento, acionamento por região da tela e regras de aplicativo que identificam classe ou título da janela.

**Pronto** e **Revisar** têm cada uma **Selecionar tudo** e **Não selecionar nenhum**, que afetam só aquela aba; **Restaurar sugestões** devolve a seleção inicial. **Ocultar os nunca usados** vem ativado por padrão; desative-o para ver e selecionar ações nunca usadas.

Com **Adicionar à biblioteca de gestos** marcado, as formas dos gestos são adicionadas à biblioteca de gestos para que outros aplicativos possam reutilizá-las; abra a opção para escolher quais desenhos adicionar. As regras de aplicativo viram aplicativos; uma regra que lista vários nomes de programa com `|` vira um grupo; a regra de área de trabalho que acompanha o StrokesPlus.net vira **Área de trabalho**; os aplicativos ignorados viram aplicativos com gestos desativados.

**Mesclar com as configurações atuais** acrescenta ao que você já tem. **Substituir os gestos atuais** limpa primeiro seus gestos, a biblioteca de gestos, os grupos e as regras de aplicativo, e mantém suas preferências. Você pode desfazer a importação com Ctrl+Z enquanto as configurações estiverem abertas.

## Sincronizar com WebDAV

As configurações podem manter uma cópia da configuração em um servidor WebDAV como o Jianguoyun (坚果云). Em **Importar e exportar → Sincronização de configuração (WebDAV)**, ative-a e informe o endereço do servidor (`https://dav.jianguoyun.com/dav/` por padrão), a conta, uma senha de aplicativo e o caminho do arquivo remoto (`我的坚果云/mousetroke-config.json` por padrão; no Jianguoyun o arquivo precisa ficar dentro de uma pasta de sincronização, escrito como “pasta/arquivo”). Teste a conexão e depois, na mesma seção, envie a configuração atual ou baixe-a e substitua-a. As senhas de aplicativo do Jianguoyun são criadas em Informações da conta → Segurança; use essa senha, não a de login. A sincronização é manual e nunca roda em segundo plano; enviar sobrescreve o arquivo remoto e baixar substitui a configuração deste computador (Ctrl+Z ou ⌘+Z desfaz enquanto as configurações estiverem abertas). As credenciais ficam em texto puro em `config.json` e não aparecem no relatório de diagnóstico.  A cópia enviada não inclui a conta, a senha de aplicativo nem as configurações de sincronização: cada computador preenche as suas, e todo o resto, preferências incluídas, vai junto no arquivo.

O endereço do servidor também pode começar com `http://`. Endereços da rede local funcionam direto; para um endereço na internet, o Mousetroke explica os riscos na primeira vez e só se conecta depois que você confirmar. http não é criptografado: a conta, a senha de aplicativo e a configuração são enviadas em texto puro; use https sempre que puder.

## Recarregar e redefinir

O motor observa o carimbo de data/hora do arquivo de configuração. O Windows verifica cerca de uma vez por segundo; o Mac verifica no ramo de manutenção agendado a cada dois segundos. Uma alteração recebida durante um gesto é aplicada após o fim da captura. JSON inválido mantém a configuração ativa anterior em uso e registra um erro no log.

Enquanto o arquivo de configuração puder ser lido, a interface não tem um botão de restaurar padrões. Para começar com os padrões integrados, encerre o Mousetroke e feche as configurações, faça backup e remova ou renomeie `config.json`, então reabra. Um arquivo ausente é inicializado com padrões específicos da plataforma. Um arquivo danificado não é sobrescrito. Clique em **Usar padrões e preservar o arquivo original** no topo da janela de configurações para voltar aos padrões; o arquivo danificado é renomeado e mantido na mesma pasta.

## Atualizações

**Preferências → Verificar atualizações automaticamente** vem ativado por padrão e consulta o GitHub uma vez por dia. Desative ali para interromper as verificações automáticas. Use **Sobre → Verificar atualizações** para uma verificação manual e **Novidades** para as notas da versão. Um item de menu de nova versão também abre o Sobre. Se não for possível acessar o GitHub, a verificação passa automaticamente para o espelho `dl.mousetroke.com`. No Windows e no Mac, o download pelo aplicativo também passa para o espelho, com a mesma verificação SHA-256.

No Windows, **Atualizar agora** baixa o executável, verifica o SHA-256 dele, substitui a cópia em execução e reinicia. **Abrir página de download** fica disponível para instalação manual.

No Mac, **Atualizar agora** baixa o DMG, confere SHA-256, identidade do bundle, versão e o requisito de assinatura, substitui o aplicativo e reinicia. O bundle antigo vai para a Lixeira após o encerramento; falha na substituição ou na transferência do reinício o restaura. **Baixar manualmente** fica disponível se a pasta de instalação não permitir gravação ou se a atualização falhar. As atualizações dentro do aplicativo evitam outro aviso de quarentena do navegador e preservam a identidade de instalação usada pelas permissões. Um download novo pelo navegador pode precisar de **Abrir Mesmo Assim** novamente.

No Linux, nada é baixado nem instalado automaticamente. Quando sai uma versão nova, aparecem uma notificação e um item no menu da bandeja. **Baixar pacote** baixa o deb no navegador; clique duas vezes nele para instalar e abra o Mousetroke de novo pelo menu de aplicativos. Aqui o SHA-256 não é conferido automaticamente; se precisar, compare com o `SHA256SUMS.txt` na página da versão.

## Desinstalar

Windows: desative **Ativar os gestos junto com o Windows** nas Preferências, use **Sair** pela área de notificação, feche as configurações e então exclua o executável e `%APPDATA%\mousetroke`, se você não precisar mais das configurações ou dos logs. Na edição portátil, depois de desativar a inicialização com o Windows, basta excluir a pasta inteira; se `data=` apontar para outro local, exclua essa pasta separadamente também.

Mac: use **Sair** pela barra de menus, feche as configurações e exclua `Mousetroke.app`. Para remover os dados também, exclua `~/Library/Application Support/mousetroke` e `~/Library/Logs/mousetroke`. Remova o Mousetroke dos itens de início nos Ajustes do Sistema. Guarde um backup exportado caso você venha a reinstalar.

Veja a [solução de problemas](troubleshooting.md) para erros de configuração e logs ausentes.
