# MUSE AI Interface by Andreunix

[Read in English](README.md)

Aplicativo nativo e gratuito para Windows para acompanhar a conversa, as
tarefas, as aprovações e o uso da sua sessão da muse.ai em uma só janela,
com o NEXO, mascote animado, e o globo de notas locais do BESTMIND Mini
integrado.

Ainda não temos um aplicativo exclusivo oficial para Windows. Esta aplicação
independente da comunidade preenche esse espaço: janela de desktop de
verdade, atalhos de teclado, início guiado e uma demonstração sintética para
explorar sem login.

> Projeto independente da comunidade andreunix, sem afiliação, endosso ou
> patrocínio da Meta. Muse e muse.ai pertencem aos seus respectivos donos.
> Nenhum logo oficial da Meta é usado.

A interface é em português do Brasil. Versão 0.2.2, Windows x64.

## Download

- Instalador: `MUSE-AI-Interface-0.2.2-Setup-x64.exe` (por usuário, Inno
  Setup, sem precisar de administrador)
- Portátil: `MUSE-AI-Interface-0.2.2-Portable.zip` (extraia em uma pasta com
  permissão de escrita e abra o `muse_nexus.exe`)

Os dois estão na página do projeto:
https://blog.andreunix.tech/pt-br/projects/muse-ai-interface/

Confira o download com o `SHA256-0.2.2.txt` publicado junto aos arquivos.

## O que ele faz

- **Início** com orientação guiada: abrir a muse.ai em janela dedicada,
  conectar a uma janela já aberta, explorar a demonstração ou abrir as notas
  locais.
- **Conversa** espelhada da janela dedicada da muse.ai, com Enter para
  enviar, Shift+Enter para quebrar a linha, rascunho preservado em falha e
  painel lateral com atividade, aprovações, identidade e cota semanal.
- **Aprovações e conectores** com filtros de rótulo permanente, contagens e
  estados de leitura. As decisões de aprovação ficam na própria muse.ai,
  onde você confirma.
- **Tarefas e metas** com agenda, pedido de nova tarefa, metas e feed.
- **Agente e uso** com percentual de consumo e avisos.
- **NEXO**, o mascote animado: reage ao estado da sessão, flutua sobre as
  outras janelas com fundo transparente (os cliques passam pelas áreas
  vazias), pode ser arrastado, clicado para voltar à conversa e clicado com
  o botão direito para abrir o menu. Abra direto com `muse_nexus.exe --nexo`.
- **BESTMIND Mini** integrado: pesquisa nas notas locais, globo interativo
  das notas e suas ligações, revisão das fontes antes de qualquer envio,
  projetos e comandos como `/buscar`, `/fontes`, `/ler`, `/conferir`,
  `/memorizar`, `/decisao` e `/retomar`. Cinco notas de exemplo fictícias
  acompanham o pacote para o globo funcionar no primeiro uso.
- **Demonstração sintética**: uma oficina de robótica fictícia que roda toda
  em memória, com respostas simuladas e sem conta. Sair da demonstração
  restaura a tela e os rascunhos anteriores.
- **Atalhos**: F1 a F6 abrem as seis áreas na ordem do menu, Ctrl+K pesquisa
  comandos, Alt+T abre os avisos e Esc fecha a busca de comandos.
- **Cofre local** para arquivamento opcional das conversas, com exportação
  em Markdown e JSON e arquivo `.musebackup` criptografado (AES-256-GCM,
  PBKDF2-SHA256).

## Como usar

1. Instale ou extraia o pacote portátil.
2. Para conhecer sem conta, clique em **Explorar demonstração**. Tudo ali é
   fictício e local.
3. Para a sua sessão, clique em **Abrir muse.ai** e entre na janela dedicada
   (precisa do Edge ou do Chrome). Use **Conectar** se ela já estiver aberta.
   Mantenha apenas as abas necessárias nessa janela.
4. O aplicativo espelha a conversa aberta e encaminha os pedidos para a
   página. Confira o resultado na muse.ai. As aprovações são confirmadas no
   site.

Na edição instalada, os dados ficam em `%LOCALAPPDATA%\MuseNexus`, incluindo
a pasta `Notas`, e a desinstalação preserva esses arquivos. Na portátil,
mantenha o `portable.flag` e a subpasta `BESTMIND-Mini` ao lado do
executável. Para atualizar, copie a pasta `data` e use uma pasta nova para a
distribuição nova. O guia completo do pacote está em
[PORTABLE.md](PORTABLE.md).

Privacidade: o perfil do navegador fica na sua máquina, as notas só são
enviadas depois que você marca os trechos, confere a prévia e confirma, e o
aplicativo não envia a pasta de notas inteira. O histórico local e as
exportações ficam legíveis no disco, então proteja a pasta de dados.

## Compilar no Windows

Use Rust com Cargo e as ferramentas de compilação do Windows.

```powershell
$env:RUSTFLAGS = "--remap-path-prefix=$HOME=/local --remap-path-prefix=$PWD=/muse"
$env:CARGO_TARGET_DIR = "$PWD\target\distribuicao"
cargo build --release --locked
cargo test --release --locked
```

O executável fica em `target/distribuicao/release/muse_nexus.exe`. Para
gerar as provas visuais sem conexão, execute com `--prova-visual 1366`,
depois `--prova-visual 1920` e por último `--prova-visual 1600`, aguardando
a saída do aplicativo entre as execuções. As capturas substituem os PNGs
homônimos em `docs/visual`.

Para gerar o pacote portátil, você também precisa do zip portátil do
BESTMIND 0.4.0 andreunix, cuja soma SHA-256 o script confere:

```powershell
./portable.ps1 -BestMindZip '.\BestMind-0.4.0-portable.zip'
./instalador.ps1 -SkipPortable
```

O instalador usa o Inno Setup 6 com o idioma português do Brasil, o ícone do
NEXO e os binários do pacote portátil. Ele não inclui o banco nem o perfil
do usuário.

## Apoie o projeto

O aplicativo é gratuito e evolui com o apoio da comunidade. Se ele ajudar
você, considere pagar um café: https://www.buymeacoffee.com/andrefixplm
Acompanhe o projeto no YouTube: https://www.youtube.com/@INOVEWARE

## Limites conhecidos

- Interface somente em português do Brasil por enquanto.
- A conexão autenticada depende do layout da página da muse.ai. Se a página
  mudar, o espelhamento pode precisar de atualização.
- As decisões de aprovação são sempre confirmadas na muse.ai, não no
  aplicativo.
- O BESTMIND Mini faz pesquisa textual offline. O BESTMIND completo é
  necessário para servidor local com API de grafo e índices existentes.
- As licenças das fontes estão em [assets/fonts](assets/fonts). A licença do
  produto ainda não foi declarada.
