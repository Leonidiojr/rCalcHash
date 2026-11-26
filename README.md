# Calculadora de Hash

[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-blue.svg)](LICENSE)

Aplicativo desktop para Windows escrito em Rust que calcula, compara e relata hashes de vários arquivos em uma interface gráfica.

O objetivo principal é **acelerar o cálculo de hash SHA-256 de arquivos e aplicações**, processando vários arquivos em paralelo e registrando os resultados de forma padronizada para conferência posterior. Os algoritmos MD5, SHA-1 e SHA-512 também estão disponíveis por compatibilidade.

## Sobre o projeto

Este software foi desenvolvido por **Leonidio Alves de Moraes Junior**, Major da Polícia Militar do Estado de Goiás, como atividade de treinamento em codificação.

Ferramentas de geração de código baseadas no Claude (Anthropic) foram utilizadas como apoio para acelerar o desenvolvimento. Todo o código foi revisado e integrado pelo autor.

> Trata-se de uma iniciativa pessoal do autor. Este software não é um produto oficial da Polícia Militar do Estado de Goiás nem de qualquer outro órgão público, e não representa posicionamento institucional.

## Funcionalidades

- Suporte a **MD5**, **SHA-1**, **SHA-256** e **SHA-512**.
- Adição de arquivos pelo seletor ou arrastando-os para a janela.
- Processamento paralelo com até 64 processos simultâneos.
- Barra de progresso individual e acompanhamento do avanço geral.
- Comparação dos resultados, agrupando arquivos com hashes iguais.
- Salvamento automático opcional em um arquivo `.txt` ao lado de cada arquivo.
- Conferência com o arquivo `.txt` calculado anteriormente.
- Exibição de informações detalhadas e do ícone do Windows Explorer para o arquivo selecionado.
- Copia do caminho completo ou do hash para a área de transferência.
- Abertura da pasta do arquivo diretamente no Explorer.
- Geração de relatório PDF com resumo, dados dos arquivos e resultados dos hashes.
- [Manual de Uso](docs/Manual%20de%20Uso.pdf) em PDF, com referências técnicas, acessível pela janela **Sobre** e pelo menu Iniciar.
- Janela **Sobre** com versão, autoria, licença, avisos de componentes de terceiros e cópia das informações para suporte.

## Como usar

> O guia completo, com capturas de tela, boas práticas para evidência digital e referências técnicas (FIPS 180-4, RFCs, ABNT NBR ISO/IEC 27037, CPP arts. 158-A a 158-F), está em [docs/Manual de Uso.pdf](docs/Manual%20de%20Uso.pdf).

1. Execute o aplicativo.
2. Clique em **Adicionar arquivos** ou arraste os arquivos para a janela.
3. Selecione o algoritmo e a quantidade de processos simultâneos.
4. Clique em **Calcular hash**.
5. Use **Comparar hashes** para identificar arquivos iguais.
6. Use **Imprimir relatório** para escolher onde salvar o relatório em PDF.

Os resultados podem ser enviados para a área de transferência pelo botão de cópia da lista ou do painel de detalhes.

## Arquivo `.txt`

Quando a opção **Salvar .txt na pasta do arquivo** está ativa, o programa grava:

```text
<hash> *<nome-do-arquivo>
```

O arquivo usa o mesmo formato textual utilizado por ferramentas como `sha256sum` e `md5sum`. Ele é salvo com o nome:

```text
<nome-do-arquivo>.<algoritmo>.txt
```

Exemplo:

```text
documento.pdf.sha256.txt
```

Antes de substituir um arquivo `.txt` existente, o programa compara seu primeiro campo com o novo hash e informa se os valores conferem ou divergem.

## Instalação

### Executar um binário já compilado

Um executável para Windows pode ser obtido em `target/release/calculadora-hash.exe`, após compilar o projeto em modo release.

### Compilar pelo código-fonte

Pré-requisitos:

- Windows
- Rust e Cargo atualizados
- Microsoft Visual C++ Build Tools, caso o Rust não tenha sido configurado com um toolchain do MSVC

Na pasta do projeto, execute:

```powershell
cargo build --release
```

O executável será criado em:

```text
target\release\calculadora-hash.exe
```

Para iniciar em modo de desenvolvimento:

```powershell
cargo run
```

## Testes

Execute os testes unitários e de integração do projeto com:

```powershell
cargo test
```

Os testes incluem validação dos cálculos de hash, comparação, geração de PDF, formatação de caminhos e detalhes dos arquivos.

## Tecnologias

- [Rust](https://www.rust-lang.org/)
- [egui / eframe](https://github.com/emilk/egui)
- [rfd](https://github.com/PolyMeilex/rfd)
- [md-5](https://crates.io/crates/md-5)
- [sha1](https://crates.io/crates/sha1)
- [sha2](https://crates.io/crates/sha2)
- [windows-sys](https://crates.io/crates/windows-sys)
- [chrono](https://crates.io/crates/chrono)

## Estrutura do projeto

```text
src/
├── main.rs       Interface, processamento paralelo e comparação
├── fileinfo.rs   Metadados e ícones do Windows Explorer
└── report.rs     Montagem do relatório em PDF
assets/rhash.ico  Ícone do programa e do instalador
tools/gerar_icone.py  Gera o rhash.ico (requer Python + Pillow)
tools/gerar_avisos_terceiros.py  Gera o THIRD-PARTY-NOTICES.txt
tools/capturar_telas.ps1  Captura as telas usadas no manual (docs/manual/img)
tools/gerar_manual.py  Gera o docs/Manual de Uso.pdf (requer reportlab e matplotlib)
docs/             Manual de Uso e suas imagens
THIRD-PARTY-NOTICES.txt  Licenças das bibliotecas incluídas no executável
build.rs          Incorpora o ícone e os dados de versão ao .exe
rHash.iss         Script do instalador (Inno Setup)
Cargo.toml        Dependências e configuração do pacote
```

## Gerar o instalador

Com o [Inno Setup](https://jrsoftware.org/isinfo.php) instalado, compile o programa e depois o script:

```powershell
cargo build --release
& "C:\Program Files\Inno Setup 7\ISCC.exe" rHash.iss
```

Antes, se a interface ou as funcionalidades mudaram, atualize o manual:

```powershell
powershell -ExecutionPolicy Bypass -File tools\capturar_telas.ps1
python tools/gerar_manual.py
```

O instalador é gerado em `target\instalador\`.

## Observações

- O aplicativo foi projetado para Windows.
- Os números de processos podem ser ajustados livremente, mas valores muito altos em unidades de armazenamento mecânicas podem reduzir o desempenho.
- MD5 e SHA-1 são úteis para identificação e compatibilidade, mas não devem ser usados como mecanismos de segurança onde resistência a colisões seja necessária.

## Licença

Distribuído sob a **Licença MIT**. Consulte o arquivo [LICENSE](LICENSE) para o texto completo (versão oficial em inglês, acompanhada de tradução informativa para o português).

Em resumo, você pode:

- **usar** o software livremente, inclusive para fins comerciais ou institucionais;
- **copiar, modificar e redistribuir** o software, no todo ou em parte, gratuitamente ou não;

desde que mantenha o aviso de direitos autorais e o texto da licença em todas as cópias ou partes substanciais.

### Isenção de garantia

O software é fornecido **"como está"**, sem garantia de qualquer tipo. O autor não se responsabiliza por danos, perdas de dados ou quaisquer consequências decorrentes do uso. Para finalidades periciais, judiciais ou de cadeia de custódia, recomenda-se validar os resultados com uma ferramenta de referência independente (por exemplo, `certutil -hashfile <arquivo> SHA256` no Windows).

### Componentes de terceiros

As bibliotecas utilizadas são distribuídas sob suas próprias licenças, em geral MIT e/ou Apache-2.0. Os textos completos estão em [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt), que também é exibido pelo botão **Componentes de terceiros** da janela Sobre e instalado junto com o programa. Ao redistribuir o executável, mantenha esse arquivo.

Sempre que alterar as dependências no `Cargo.toml`, gere o arquivo novamente antes de compilar a versão de distribuição:

```powershell
python tools/gerar_avisos_terceiros.py
```

## Autor

**Leonidio Alves de Moraes Junior**

Copyright © 2026 Leonidio Alves de Moraes Junior.
