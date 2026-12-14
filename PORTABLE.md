# MUSE AI Interface 0.2.2 com NEXO e BESTMIND Mini

Projeto independente da comunidade andreunix, sem afiliação com a Meta.

Na edição instalada, use o menu Iniciar. Seus dados ficam em %LOCALAPPDATA%\MuseNexus, incluindo a pasta Notas. A desinstalação preserva esses arquivos. O instalador oferece um atalho que ativa o NEXO automaticamente.

Na edição portátil, extraia toda a pasta em um local com permissão de escrita no Windows x64. Abra **muse_nexus.exe**. Mantenha o arquivo portable.flag e a subpasta BESTMIND-Mini ao lado do executável. Para atualizar, faça uma cópia da pasta data e use uma pasta nova para a distribuição.

Para abrir o MUSE já com o mascote flutuante, use `muse_nexus.exe --nexo`. No Windows, os espaços transparentes deixam os cliques passarem para a janela de trás.

## Experimente sem login

1. Clique em **Notas locais** e pesquise **Polaris**. Abra a nota completa e confira a referência. Você pode copiar a prévia.
2. Em **Configurar**, abra a pasta Notas. Adicione Markdown ou PDFs com camada de texto. O Mini atualiza o índice ao pesquisar.
3. Clique no robô da tela inicial ou em **NEXO / BESTMIND → Mascote**. Ative a janela flutuante. Arraste o robô para mover, clique para voltar à conversa e use o botão direito para abrir o menu. A janela acompanha o aplicativo enquanto ele estiver aberto.
4. A demonstração da oficina usa somente dados simulados. Saia dela para acessar os seus arquivos.

## Globo de notas

Entre em **Notas locais → Globo** ou **NEXO / BESTMIND → Globo**. Arraste a esfera ou use **Girar ←** e **Girar →**. Ajuste o zoom com **−** e **+**. Clique em um ponto ou título para ler a nota e ver suas conexões. A busca ao lado filtra a lista. Clique em **Atualizar** depois de editar a pasta.

O globo exibe até 500 notas da fonte vinculada. As linhas mostram vínculos indexados pelo BESTMIND, como referências em Markdown com `[[Nome da nota]]`. Notas com a marca de outro projeto ficam ocultas. O Mini traz cinco notas de exemplo que podem ser removidas. O BESTMIND completo precisa de servidor local com a API de grafo e uma configuração acessível.

## Usar com a Muse

Abra a muse.ai na janela dedicada e faça login. A conexão precisa do Edge ou Chrome. O perfil do navegador continua no Windows em %LOCALAPPDATA%\MuseNexus\BrowserProfile. Use uma conta por perfil. Quem mudar de conta deve usar outra cópia limpa do pacote para manter o arquivo local separado.

Em **Conversa → BESTMIND → Configurar**, escolha **Usar Minhas notas** ou teste a conexão, selecione o cérebro e a fonte e crie um projeto. A caixa ao lado do nome liga a pesquisa antes de enviar. Marque apenas os trechos que deseja compartilhar, confira a prévia e confirme o envio. A Muse recebe esses trechos na nuvem. O app não envia a pasta de notas. As decisões de aprovação permanecem na muse.ai.

- **/buscar** e **/fontes** pesquisam e preparam referências. **/ler** permite abrir a nota por um resultado.
- **/conferir** prepara a comparação de uma resposta com as fontes selecionadas. A análise é feita pela Muse após envio.
- **/memorizar** e **/decisao** abrem uma nota para revisão. Habilite a escrita em Configurar e aplique a permissão do Mini. Cada nota requer confirmação. O destino é data\Notas\inbox.
- **/retomar** busca até cinco das últimas notas registradas no projeto. Vincule o mesmo projeto em outra conversa para recuperá-las.
- **/cerebros** abre a configuração. Os comandos também aparecem em **Skills** e na pesquisa **Ctrl+K**.

## Como funciona o Mini

Esta edição usa o executável oficial BESTMIND 0.4.0 em modo servidor local e MCP, sem interface extra, instalador, modelos ou embeddings. A pesquisa textual funciona offline. As notas comuns são compartilhadas dentro do cérebro. Os projetos separam as decisões marcadas pelo MUSE. Para isolar acervos independentes, selecione cérebros separados no BESTMIND completo.

Aponte para um bestmind.exe externo e opcionalmente seu config.toml para usar índices já existentes. Verifique os provedores configurados nessa instalação. Ela controla as permissões de escrita no servidor, no cérebro e na pasta. A instalação completa pode manter o servidor ativo ao encerrar o cliente.

## Cofre

O arquivamento de conversas é opcional. Só entram as mensagens carregadas na página durante o uso e dados disponíveis ao aplicativo. Cole SOUL e Memória nos campos do cofre. O histórico local, as versões do SQLite, as notas e as exportações MD e JSON ficam legíveis no disco. Proteja a pasta data. Distribua apenas o ZIP original.

O arquivo .musebackup usa AES-256-GCM com senha derivada por PBKDF2-SHA256. Guarde a senha. A restauração cria uma versão local antes de substituir o conteúdo do cofre. Vincule novamente os projetos e reative o arquivamento se desejar. Guarde também uma cópia de data\Notas, pois o backup contém referências às notas. Login, máquina remota e arquivos externos ficam fora do backup.
