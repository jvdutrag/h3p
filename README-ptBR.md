# H3P

🇺🇸 [Read in English](README.md)

O **H3P** é um app desktop, em Rust e [Slint](https://slint.dev), para configurar o fone **QCY H3 Pro** por Bluetooth Low Energy (BLE), sem
o app oficial da QCY. Ele fala o protocolo RCSP da JieLi (chip AC697x) com as extensões da QCY, descoberto por engenharia
reversa e documentado em [docs/reverse-engineering.md](docs/reverse-engineering.md).

> Projeto independente, **sem vínculo com a QCY nem com a JieLi**. Foi feito para um único modelo (QCY H3 Pro, firmware 2.4.0).
> Use por sua conta e risco: o app escreve configurações na memória do fone.

## O que ele faz

| Aba / local          | Função                                                                                                                                                                            |
| -------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **ANC**              | Modo (normal, transparente, cancelamento de ruído, adaptativo) e nível (barulho, viagem, interior)                                                                                |
| **EQ**               | Presets do fone (Predefinido, Popular, Bass pesados, Rock, Suave, Clássico, Som espacial) e EQ manual de 10 bandas (−8…+8 dB), com o master gain calculado como o app oficial faz |
| **Keys**             | Remapeia as teclas: volume −/+ (1 clique e segurar) e multifuncional (1 a 4 cliques e segurar)                                                                                    |
| **General**          | Modo jogo, balanço esquerdo/direito, nome BLE, volume dos avisos, desligar após desconectar, desligamento programado, idioma dos avisos                                           |
| **Advanced ⚠**       | LDAC, conexão dupla e modo sono (todos pedem confirmação)                                                                                                                         |
| **Ícone na bandeja** | Troca o modo de ANC sem abrir a janela (barra de menus no macOS, área de notificação no Windows e no Linux)                                                                       |

Também mostra a bateria e acompanha mudanças feitas pelo botão físico do fone (ANC e modo jogo).

### Operações que pedem confirmação

LDAC, conexão dupla e Som espacial **reiniciam o fone** (ele volta em 10–20 s e o app reconecta). O modo sono **bloqueia todos
os botões**, inclusive o de desligar. A saída é desativá-lo no app ou ligar o cabo de carga e tirá-lo.

### O que não faz, de propósito

Atualização de firmware (OTA), reset de fábrica, restaurar padrão e limpar pareamentos. São operações que podem inutilizar
o fone, e nada disso é necessário para configurá-lo.

## Sistemas suportados

| Sistema | Arquivo da release | Situação |
| ------- | ------------------ | -------- |
| **macOS** 11 ou mais recente (Apple silicon e Intel) | `H3P-<versão>-macos-universal.dmg` | Desenvolvido e testado com o fone real |
| **Windows** 10 ou mais recente, 64 bits | `H3P-<versão>-windows-x64-setup.exe` e `…-portable.zip` | Compilado e empacotado. **Não testado** com o fone |
| **Linux** x86_64 e aarch64 | `.deb`, `.rpm` e `.tar.gz` | Compilado no Ubuntu 22.04. **Não testado** com o fone |

Os pacotes de Linux rodam no Ubuntu 22.04 ou mais recente, Debian 12 ou mais recente, Fedora 36 ou mais recente, e no Arch
atual (pelo `.tar.gz`). Requisitos: Bluetooth com suporte a BLE. No macOS, o app precisa de permissão em Ajustes do
Sistema → Privacidade e Segurança → Bluetooth. Sem ela, o app mostra "sem acesso ao Bluetooth" depois de 10 s.

## Instalar

Baixe os arquivos da release no GitHub. Publicar uma release compila e anexa esses arquivos; eles aparecem quando o
workflow Release termina.

**macOS.** Abra o `.dmg` e arraste `H3P.app` para Aplicativos. O app tem assinatura ad hoc e não é notarizado, então a
primeira abertura é confirmada pelo menu de contexto (Abrir) ou, depois, em Privacidade e Segurança → Abrir Mesmo Assim.

**Windows.** Execute o instalador ou descompacte o zip portátil e rode `h3p.exe`. O SmartScreen avisa porque o exe
não tem certificado da Microsoft: Mais informações → Executar mesmo assim. O zip portátil não precisa de instalador nem de
runtime extra.

**Linux.** No Debian, Ubuntu e derivados:

```bash
sudo apt install ./h3p_<versão>-1_<arch>.deb
```

No Fedora:

```bash
sudo dnf install ./h3p-<versão>-1.<arch>.rpm
```

`<arch>` é `amd64` / `x86_64` ou `arm64` / `aarch64`. O pacote instala o `h3p` e puxa o BlueZ e as bibliotecas de
desktop. No Arch e em outras distribuições, descompacte o `.tar.gz` e rode `./h3p` depois de instalar BlueZ
(`bluez`), D-Bus, Wayland, fontconfig, libxkbcommon, as bibliotecas cliente do X11 e libglvnd. O ícone na bandeja usa
StatusNotifierItem (o KDE já tem; no GNOME em geral precisa da extensão AppIndicator).

## Releases

Crie e publique uma GitHub Release cuja tag seja `v` mais a versão do `Cargo.toml` (nesta árvore, `v0.1.0`). Isso roda o
[`.github/workflows/release.yml`](.github/workflows/release.yml), que compila cada artefato acima e anexa na release. Um
rascunho não dispara o build. O workflow também pode ser executado à mão na aba Actions; essa execução guarda os arquivos
como artefatos e não publica uma release.

## Como o app usa o Bluetooth

- **A janela só segura a conexão enquanto tem foco.** Ao perder o foco ou fechar, ela libera o fone. O fone aceita um
  controlador BLE por vez, então isso permite que o app do celular conecte. Enquanto o app está conectado, o celular não consegue.
- O áudio (Bluetooth Clássico) é independente: o fone continua tocando em qualquer aparelho enquanto o app configura por BLE.
- Se o fone não aparecer, feche o app QCY no celular e confira se ele está ligado.
- Uma conexão BLE ociosa gerou uma leve crepitação no lado direito da unidade testada. Por isso o app não fica conectado em segundo plano.
- A tela mostra a edição na hora. Se uma leitura do fone chegar atrasada, ela não desfaz a sua escolha mais recente. Balanço e
  bandas do EQ agrupam mudanças rápidas antes de gravar e, ao terminar, a tela é reconciliada com o valor lido do fone.

## Linha de comando de diagnóstico

```bash
cargo run -- --scan                      # escaneia 10 s e mostra bateria e MAC pelo anúncio
cargo run -- --frames                    # imprime os frames e TLVs gerados (JSON)
cargo run -- --parse <hex> [--chunks N]  # decodifica frames inteiros ou remontados de N pedaços
RUST_LOG=h3p=debug cargo run             # mostra TX/RX no stderr
QCY_CHUNK=1 cargo run                    # limita cada escrita a 20 bytes (diagnóstico)
```

## Estrutura do código

```
src/protocol/       codificação e decodificação dos frames, TLVs, EQ e teclas (puro, sem I/O)
src/ble/            transporte e sessão BLE (btleplug)
src/controller.rs   comandos, releituras e reconexão
src/tray/           ícone na bandeja (macOS, Windows, Linux)
src/ui_bridge.rs    aplica as atualizações do controlador na thread da interface
ui/                 interface Slint (app.slint, globals.slint, pages/, components.slint)
lang/               traduções (.po) embutidas no binário
docs/               engenharia reversa e especificação do protocolo
packaging/          pacotes da release, gerados pelo GitHub Actions
.github/workflows/  workflow da release
scripts/            atualização do catálogo de traduções
```

Compilar a partir do código exige Rust 1.85 ou mais recente (`cargo run --release` abre o app). No Linux, instale
`pkg-config`, `libdbus-1-dev`, `libwayland-dev`, `libfontconfig1-dev` e `libxkbcommon-dev`. No macOS, um build iniciado
pelo terminal precisa da permissão de Bluetooth nesse terminal.

Para desenvolver a interface com recarga ao salvar, e para validar o código:

```bash
SLINT_LIVE_PREVIEW=1 cargo run --features slint/live-preview
cargo test
cargo clippy --all-targets -- -D warnings
```

## Documentação do protocolo

Tudo o que foi descoberto sobre o fone está em [docs/reverse-engineering.md](docs/reverse-engineering.md): identificação do
hardware, GATT, formato dos frames, tabela de comandos, eventos, a especificação para implementar um cliente em qualquer
plataforma (Parte 9) e vetores de teste com bytes validados no fone (Apêndice A). Serve também para quem quiser suportar
outros modelos QCY com chip JieLi.

## Licença

GPL-3.0-only, conforme o `Cargo.toml`.
